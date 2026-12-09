use crate::{
    adapters::github::publish::{Publisher, TOOL_NAME},
    agent::{Agent, Outcome, Run, SessionEvent},
    validation::{self, ValidationError},
    workflow::{CodexSettings, ValidationSettings},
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
    validation: Option<Arc<ValidationSettings>>,
}

struct Session {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    handed_off: bool,
    validated: Option<String>,
    validation_block: Option<Outcome>,
}

impl Codex {
    pub fn new(settings: CodexSettings, tracker_secret: String) -> Self {
        Self {
            settings,
            tracker_secret,
            publisher: None,
            validation: None,
        }
    }

    pub fn with_publisher(mut self, publisher: Publisher) -> Self {
        self.publisher = Some(Arc::new(publisher));
        self
    }

    pub fn with_validation(mut self, settings: ValidationSettings) -> Self {
        self.validation = Some(Arc::new(settings));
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
        let validation = self.validation.clone();
        async move {
            if *stop.borrow() {
                return Outcome::Cancelled;
            }
            if !run.cwd.is_absolute() || run.cwd.canonicalize().ok().as_ref() != Some(&run.cwd) {
                return Outcome::Permanent("invalid_session_directory");
            }
            if (publisher.is_some() || validation.is_some())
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
                handed_off: false,
                validated: None,
                validation_block: None,
            };
            let result = tokio::select! {
                biased;
                _ = stop.wait_for(|requested| *requested) => Outcome::Cancelled,
                result = session.execute(&settings, &run, &events, publisher.as_deref(), validation.as_deref()) => {
                    result.map_or_else(|outcome| outcome, |()| Outcome::Completed)
                }
            };
            let handed_off = session.handed_off;
            let validation_block = session.validation_block.take();
            drop(session);
            let status = terminate(&mut child).await;
            drain.abort();
            if let Some(blocked) = validation_block {
                blocked
            } else if result == Outcome::Cancelled {
                result
            } else if handed_off {
                Outcome::HandedOff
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

impl Session {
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
        serde_json::from_slice(&line).map_err(|_| Outcome::Permanent("invalid_agent_json"))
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
        events: &mpsc::UnboundedSender<SessionEvent>,
        publisher: Option<&Publisher>,
        validation: Option<&ValidationSettings>,
    ) -> Result<(), Outcome> {
        let read = Duration::from_millis(settings.read_timeout_ms);
        let silence = Duration::from_millis(settings.turn_timeout_ms);
        let mut initialize =
            json!({"clientInfo": {"name": "meloetta", "version": env!("CARGO_PKG_VERSION")}});
        if publisher.is_some() || validation.is_some() {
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
        let mut tools = Vec::new();
        if publisher.is_some() {
            tools.push(Publisher::tool_spec());
        }
        if validation.is_some() {
            tools.push(validation::tool_spec());
        }
        if !tools.is_empty() {
            thread_params["dynamicTools"] = json!(tools);
            writable_roots.push(run.cwd.join(".git"));
        }
        let thread = self
            .request(json!(2), "thread/start", thread_params, read)
            .await?;
        let thread = thread["thread"]["id"]
            .as_str()
            .ok_or(Outcome::Permanent("agent_thread_missing"))?;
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
            let _ = events.send(SessionEvent::Started {
                key: run.key,
                session_id: format!("{thread}-{turn}"),
            });
            self.wait_for_turn(thread, turn, silence, run, publisher, validation)
                .await?;
            if self.validation_block.is_some() {
                break;
            }
            let (reply, refreshed) = oneshot::channel();
            events
                .send(SessionEvent::TurnCompleted {
                    key: run.key,
                    reply,
                })
                .map_err(|_| Outcome::Cancelled)?;
            refreshed.await.map_err(|_| Outcome::Cancelled)??;
            if self.handed_off {
                break;
            }
        }
        Ok(())
    }

    async fn wait_for_turn(
        &mut self,
        thread: &str,
        turn: &str,
        silence: Duration,
        run: &Run,
        publisher: Option<&Publisher>,
        validation: Option<&ValidationSettings>,
    ) -> Result<(), Outcome> {
        let mut report_deadline = None;
        loop {
            let deadline = report_deadline.unwrap_or_else(|| Instant::now() + silence);
            let message = timeout_at(deadline, self.receive())
                .await
                .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
            let params = &message["params"];
            if let Some(id) = message.get("id").filter(|id| id.is_string() || id.is_i64())
                && message["method"] == "item/tool/call"
                && params["threadId"] == thread
                && params["turnId"] == turn
                && params["namespace"].is_null()
            {
                let arguments = &params["arguments"];
                let result = match params["tool"].as_str() {
                    _ if self.validation_block.is_some() => {
                        Err("validation blocked: explicit operator resume required".into())
                    }
                    Some(validation::TOOL_NAME) if validation.is_some() && self.handed_off => {
                        Err("request: publication already handed off".into())
                    }
                    Some(validation::TOOL_NAME) if let Some(settings) = validation => {
                        self.validated = None;
                        match validation::validate(settings, run, arguments).await {
                            Ok(commit) => {
                                let message = format!("validation succeeded for {commit}");
                                self.validated = Some(commit);
                                Ok(message)
                            }
                            Err(ValidationError::Request(reason)) => Err(reason.into()),
                            Err(ValidationError::Failed) => {
                                Err("required checks failed (exit 1)".into())
                            }
                            Err(ValidationError::Blocked(reason)) => {
                                let message = format!("validation blocked: {reason}");
                                self.validation_block = Some(Outcome::ValidationBlocked {
                                    command: settings.command.clone(),
                                    reason,
                                });
                                // Allow Codex to receive the result and end the turn.
                                report_deadline = Some(Instant::now() + Duration::from_secs(5));
                                Err(message)
                            }
                        }
                    }
                    Some(TOOL_NAME) if let Some(publisher) = publisher => {
                        let host_validated = self
                            .validated
                            .as_deref()
                            .is_some_and(|sha| arguments["commit"].as_str() == Some(sha));
                        if self.handed_off {
                            Err("request: publication already handed off".into())
                        } else if validation.is_some() && !host_validated {
                            Err("request: validate this commit before publication".into())
                        } else {
                            let result = publisher
                                .publish_with_validation(
                                    &run.ticket,
                                    &run.cwd,
                                    arguments,
                                    host_validated,
                                )
                                .await;
                            self.handed_off = result.is_ok();
                            result
                        }
                    }
                    _ => Err("request: dynamic tool unavailable".into()),
                };
                let (success, text) = match result {
                    Ok(text) => (true, text),
                    Err(error) => (false, error),
                };
                timeout_at(
                    report_deadline.unwrap_or_else(|| Instant::now() + silence),
                    self.send(tool_reply(id, success, &text)),
                )
                .await
                .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
                continue;
            }
            timeout_at(deadline, self.reject(&message))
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
