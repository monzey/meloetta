use crate::{
    adapters::github::publish::{FEEDBACK_TOOL, HANDOFF_TOOL, Publisher, TOOL_NAME},
    agent::{Agent, Outcome, Run, SessionEvent, TokenUsage},
    workflow::CodexSettings,
};
use serde_json::{Value, json};
use std::{io, process::Stdio, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{mpsc, oneshot, watch},
    time::{Instant, timeout, timeout_at},
};

pub struct Codex {
    settings: CodexSettings,
    tracker_secret: String,
    publisher: Option<Arc<Publisher>>,
}

struct Session<'a> {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    key: u64,
    thread_id: Option<String>,
    events: &'a mpsc::UnboundedSender<SessionEvent>,
    handed_off: Option<Outcome>,
    review_retry: Option<&'static str>,
}

impl Codex {
    pub fn new(settings: CodexSettings, tracker_secret: String) -> Self {
        Self {
            settings,
            tracker_secret,
            publisher: None,
        }
    }

    pub fn with_publisher(mut self, publisher: Publisher) -> Self {
        self.publisher = Some(Arc::new(publisher));
        self
    }
}

impl Agent for Codex {
    fn run(
        &self,
        run: Run,
        mut stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let settings = self.settings.clone();
        let tracker_secret = self.tracker_secret.clone();
        let publisher = self.publisher.clone();
        async move {
            if *stop.borrow() {
                return Outcome::Cancelled;
            }
            if !run.cwd.is_absolute() || run.cwd.canonicalize().ok().as_ref() != Some(&run.cwd) {
                return Outcome::Permanent("invalid_session_directory");
            }
            if publisher.is_some()
                && !std::fs::symlink_metadata(run.cwd.join(".git")).is_ok_and(|meta| meta.is_dir())
            {
                return Outcome::Permanent("invalid_session_git_directory");
            }
            let mut command = Command::new("bash");
            command
                .args(["--noprofile", "--norc", "-lc", &settings.command])
                .current_dir(&run.cwd)
                .env_clear()
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .process_group(0)
                .kill_on_drop(true);
            for name in [
                "PATH",
                "HOME",
                "USER",
                "LANG",
                "TERM",
                "CODEX_HOME",
                "OPENAI_API_KEY",
                "SSL_CERT_FILE",
                "SSL_CERT_DIR",
                "XDG_RUNTIME_DIR",
            ] {
                if name != tracker_secret
                    && let Some(value) = std::env::var_os(name)
                {
                    command.env(name, value);
                }
            }
            let Ok(mut child) = command.spawn() else {
                return Outcome::Permanent("agent_command_unavailable");
            };
            let mut stderr = child.stderr.take().expect("piped stderr");
            let drain =
                tokio::spawn(
                    async move { tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await },
                );
            let mut session = Session {
                input: child.stdin.take().expect("piped stdin"),
                output: BufReader::new(child.stdout.take().expect("piped stdout")),
                key: run.key,
                thread_id: None,
                events: &events,
                handed_off: None,
                review_retry: None,
            };
            let result = tokio::select! {
                biased;
                _ = stop.wait_for(|requested| *requested) => Outcome::Cancelled,
                result = session.execute(&settings, &run, publisher.as_deref()) => {
                    result.map_or_else(|outcome| outcome, |()| Outcome::Completed)
                }
            };
            let handed_off = session.handed_off.take();
            drop(session);
            let status = terminate(&mut child).await;
            drain.abort();
            if let Some(outcome) = handed_off {
                outcome
            } else if result == Outcome::Cancelled {
                result
            } else if status.as_ref().ok().and_then(|status| status.code()) == Some(127) {
                Outcome::Permanent("agent_command_unavailable")
            } else {
                result
            }
        }
    }
}

async fn terminate(child: &mut Child) -> io::Result<std::process::ExitStatus> {
    if let Some(id) = child.id() {
        let group = -(id as libc::pid_t);
        // The child was launched in a new group so its descendants can be stopped together.
        unsafe {
            libc::kill(group, libc::SIGTERM);
        }
        let signal_deadline = Instant::now() + Duration::from_secs(5);
        let result = timeout_at(signal_deadline, child.wait()).await;
        loop {
            if unsafe { libc::kill(group, 0) } != 0 {
                break;
            }
            if Instant::now() >= signal_deadline {
                unsafe {
                    libc::kill(group, libc::SIGKILL);
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        if let Ok(status) = result {
            return status;
        }
    }
    child.wait().await
}

impl Session<'_> {
    async fn send(&mut self, value: Value) -> Result<(), Outcome> {
        let mut bytes =
            serde_json::to_vec(&value).map_err(|_| Outcome::Permanent("agent_encoding_error"))?;
        bytes.push(b'\n');
        self.input
            .write_all(&bytes)
            .await
            .map_err(|_| Outcome::Transient("agent_input_closed"))
    }

    async fn receive(&mut self) -> Result<Value, Outcome> {
        use tokio::io::AsyncReadExt;
        const MAX_MESSAGE: u64 = 10 * 1024 * 1024;
        let mut line = Vec::new();
        if (&mut self.output)
            .take(MAX_MESSAGE + 1)
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| Outcome::Transient("agent_read_failed"))?
            == 0
        {
            return Err(Outcome::Transient("agent_output_closed"));
        }
        if line.len() as u64 > MAX_MESSAGE || line.last() != Some(&b'\n') {
            return Err(Outcome::Permanent("invalid_agent_frame"));
        }
        let message =
            serde_json::from_slice(&line).map_err(|_| Outcome::Permanent("invalid_agent_json"))?;
        let event = self
            .metrics_event(&message)
            .unwrap_or(SessionEvent::Activity { key: self.key });
        let _ = self.events.send(event);
        Ok(message)
    }

    fn metrics_event(&self, message: &Value) -> Option<SessionEvent> {
        if message.get("id").is_some() {
            return None;
        }
        let params = &message["params"];
        let (totals, rate_limits) = match message["method"].as_str()? {
            "thread/tokenUsage/updated"
                if self.thread_id.is_some()
                    && params["threadId"].as_str() == self.thread_id.as_deref() =>
            {
                (&params["tokenUsage"]["total"], &Value::Null)
            }
            "codex/event/token_count" => {
                let event = &params["msg"];
                let thread = params["conversationId"].as_str();
                let totals = match self.thread_id.as_deref() {
                    Some(active) if thread.is_none_or(|thread| thread == active) => {
                        &event["info"]["total_token_usage"]
                    }
                    _ => &Value::Null,
                };
                (totals, &event["rate_limits"])
            }
            "account/rateLimits/updated" => (&Value::Null, &params["rateLimits"]),
            _ => return None,
        };
        let count = |fields: &[&str]| fields.iter().find_map(|field| totals[*field].as_u64());
        let usage = TokenUsage {
            input_tokens: count(&["inputTokens", "input_tokens", "prompt_tokens"]),
            output_tokens: count(&["outputTokens", "output_tokens", "completion_tokens"]),
            total_tokens: count(&["totalTokens", "total_tokens"]),
        };
        let rate_limits = rate_limits.as_object().cloned();
        if usage == TokenUsage::default() && rate_limits.is_none() {
            return None;
        }
        Some(SessionEvent::Metrics {
            key: self.key,
            usage,
            rate_limits,
        })
    }

    async fn reject(&mut self, message: &Value) -> Result<bool, Outcome> {
        if let (Some(method), Some(id)) = (message["method"].as_str(), message.get("id")) {
            let reply = match method {
                "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
                    json!({"id": id, "result": {"decision": "decline"}})
                }
                "item/tool/call" => tool_reply(id, false, "request: dynamic tool unavailable"),
                _ => {
                    json!({"id": id, "error": {"code": -32601, "message": "Interactive requests are unavailable"}})
                }
            };
            self.send(reply).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn request(
        &mut self,
        id: Value,
        method: &str,
        params: Value,
        deadline: Duration,
    ) -> Result<Value, Outcome> {
        timeout(deadline, async {
            self.send(json!({"id": id, "method": method, "params": params}))
                .await?;
            loop {
                let message = self.receive().await?;
                if !self.reject(&message).await? && message.get("id") == Some(&id) {
                    return message
                        .get("result")
                        .cloned()
                        .ok_or(Outcome::Permanent("agent_request_rejected"));
                }
            }
        })
        .await
        .map_err(|_| Outcome::Transient("agent_request_timeout"))?
    }

    async fn execute(
        &mut self,
        settings: &CodexSettings,
        run: &Run,
        publisher: Option<&Publisher>,
    ) -> Result<(), Outcome> {
        let read = Duration::from_millis(settings.read_timeout_ms);
        let silence = Duration::from_millis(settings.turn_timeout_ms);
        let mut initialize =
            json!({"clientInfo": {"name": "meloetta", "version": env!("CARGO_PKG_VERSION")}});
        if publisher.is_some() {
            initialize["capabilities"] = json!({"experimentalApi": true});
        }
        self.request(json!(1), "initialize", initialize, read)
            .await?;
        timeout(read, self.send(json!({"method": "initialized"})))
            .await
            .map_err(|_| Outcome::Transient("agent_request_timeout"))??;
        let cwd = run
            .cwd
            .to_str()
            .ok_or(Outcome::Permanent("invalid_session_directory"))?;
        let mut thread_params = json!({
            "cwd": cwd, "approvalPolicy": "never", "sandbox": "workspace-write", "ephemeral": true
        });
        let mut writable_roots = vec![run.cwd.clone()];
        if let Some(publisher) = publisher {
            let mut tools = vec![Publisher::tool_spec()];
            if publisher.review_enabled() {
                tools.extend(Publisher::review_tool_specs());
            }
            thread_params["dynamicTools"] = json!(tools);
            writable_roots.push(run.cwd.join(".git"));
        }
        let thread = self
            .request(json!(2), "thread/start", thread_params, read)
            .await?;
        let thread = thread["thread"]["id"]
            .as_str()
            .ok_or(Outcome::Permanent("agent_thread_missing"))?;
        self.thread_id = Some(thread.to_owned());
        for turn_number in 1..=run.max_turns {
            let prompt = if turn_number == 1 {
                &run.prompt
            } else {
                "Continue working on this issue from the current state."
            };
            let turn = self
                .request(
                    json!(format!("turn-{turn_number}")),
                    "turn/start",
                    json!({
                        "cwd": cwd,
                        "threadId": thread,
                        "approvalPolicy": "never",
                        "sandboxPolicy": {
                            "type": "workspaceWrite",
                            "writableRoots": writable_roots,
                            "networkAccess": false,
                            "excludeSlashTmp": true,
                            "excludeTmpdirEnvVar": true
                        },
                        "input": [{"type": "text", "text": prompt, "text_elements": []}]
                    }),
                    read,
                )
                .await?;
            let turn = turn["turn"]["id"]
                .as_str()
                .ok_or(Outcome::Permanent("agent_turn_missing"))?;
            let _ = self.events.send(SessionEvent::Started {
                key: self.key,
                session_id: format!("{thread}-{turn}"),
            });
            self.wait_for_turn(thread, turn, silence, run, publisher)
                .await?;
            if self.handed_off == Some(Outcome::ReviewReady) {
                return Ok(());
            }
            let (reply, refreshed) = oneshot::channel();
            self.events
                .send(SessionEvent::TurnCompleted {
                    key: self.key,
                    reply,
                })
                .map_err(|_| Outcome::Cancelled)?;
            refreshed.await.map_err(|_| Outcome::Cancelled)??;
            if self.handed_off.is_some() || self.review_retry.is_some() {
                break;
            }
        }
        self.review_retry
            .map_or(Ok(()), |reason| Err(Outcome::Transient(reason)))
    }

    async fn wait_for_turn(
        &mut self,
        thread: &str,
        turn: &str,
        silence: Duration,
        run: &Run,
        publisher: Option<&Publisher>,
    ) -> Result<(), Outcome> {
        loop {
            let message = timeout(silence, self.receive())
                .await
                .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
            let params = &message["params"];
            if let Some((publisher, id)) =
                publisher.zip(message.get("id").filter(|id| id.is_string() || id.is_i64()))
                && message["method"] == "item/tool/call"
                && params["threadId"] == thread
                && params["turnId"] == turn
                && params["namespace"].is_null()
                && let Some(tool) = params["tool"].as_str().filter(|tool| {
                    *tool == TOOL_NAME
                        || publisher.review_enabled()
                            && matches!(*tool, FEEDBACK_TOOL | HANDOFF_TOOL)
                })
            {
                let result = self
                    .call_tool(publisher, run, tool, &params["arguments"])
                    .await;
                let (success, text) = match result {
                    Ok(url) => (true, url),
                    Err(error) => (false, error),
                };
                timeout(silence, self.send(tool_reply(id, success, &text)))
                    .await
                    .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
                continue;
            }
            timeout(silence, self.reject(&message))
                .await
                .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
            if message["method"] == "turn/completed"
                && params["threadId"] == thread
                && params["turn"]["id"] == turn
            {
                let turn = &params["turn"];
                return match turn["status"].as_str() {
                    Some("completed") => Ok(()),
                    Some("interrupted") => Err(Outcome::Transient("agent_interrupted")),
                    Some("failed")
                        if matches!(
                            turn["error"]["codexErrorInfo"].as_str(),
                            Some(
                                "rateLimitExceeded"
                                    | "flexUnavailable"
                                    | "serverOverloaded"
                                    | "internalServerError"
                            )
                        ) =>
                    {
                        Err(Outcome::Transient("agent_temporarily_unavailable"))
                    }
                    _ => Err(Outcome::Permanent("agent_turn_failed")),
                };
            }
        }
    }

    async fn call_tool(
        &mut self,
        publisher: &Publisher,
        run: &Run,
        tool: &str,
        args: &Value,
    ) -> Result<String, String> {
        if self.handed_off.is_some() {
            return Err("request: publication already handed off".into());
        }
        let (events, key) = (self.events, self.key);
        let observe = |observation| {
            let _ = events.send(SessionEvent::ReviewObserved { key, observation });
        };
        match tool {
            TOOL_NAME => {
                let observation = publisher.publish(&run.ticket, &run.cwd, args).await?;
                let url = observation.pull_url.clone();
                observe(observation);
                if publisher.review_enabled() {
                    self.review_retry = Some("review_handoff_pending");
                } else {
                    self.handed_off = Some(Outcome::HandedOff);
                }
                Ok(url)
            }
            FEEDBACK_TOOL => {
                let result = publisher.feedback(&run.ticket, args, observe).await;
                if result.is_err() {
                    self.review_retry.get_or_insert("review_feedback_failed");
                } else if self.review_retry == Some("review_feedback_failed") {
                    self.review_retry = None;
                }
                result
            }
            HANDOFF_TOOL => {
                let (ready, acknowledged) = oneshot::channel();
                self.events
                    .send(SessionEvent::HandoffStarted {
                        key: self.key,
                        ready,
                    })
                    .map_err(|_| "request: inactive attempt")?;
                acknowledged
                    .await
                    .map_err(|_| "request: inactive attempt")?;
                let result = publisher
                    .handoff(&run.ticket, &run.cwd, args, observe)
                    .await;
                if result.is_ok() {
                    self.handed_off = Some(Outcome::ReviewReady);
                } else {
                    self.review_retry = Some("review_handoff_pending");
                    let _ = self
                        .events
                        .send(SessionEvent::HandoffFailed { key: self.key });
                }
                result
            }
            _ => unreachable!("tool name was checked"),
        }
    }
}

fn tool_reply(id: &Value, success: bool, text: &str) -> Value {
    json!({
        "id": id,
        "result": {
            "success": success,
            "contentItems": [{"type": "inputText", "text": text}]
        }
    })
}
