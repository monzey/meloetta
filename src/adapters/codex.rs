use crate::{
    adapters::{
        github::publish::{FEEDBACK_TOOL, HANDOFF_TOOL, PublicationSession, Publisher, TOOL_NAME},
        terminate,
    },
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, Outcome, Run, SecretRedactor,
        SessionEvent, TokenUsage, TurnDecision, extract_agent_tool_name, relative_path_summary,
        sanitize_turn_summary,
    },
    workflow::{AgentKind, CodexSettings},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use time::OffsetDateTime;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, ChildStdout, Command},
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

fn turn_input(run: &Run, prompt: &str, turn_number: u64) -> Vec<Value> {
    let mut input = vec![json!({"type": "text", "text": prompt, "text_elements": []})];
    if turn_number != 1 {
        return input;
    }
    for attachment in &run.ticket.attachments {
        if attachment.status != "available"
            || !matches!(attachment.media.as_str(), "png" | "jpeg" | "webp")
        {
            continue;
        }
        let relative = Path::new(&attachment.path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| matches!(component, Component::ParentDir))
        {
            continue;
        }
        let absolute = run.cwd.join(relative);
        if !absolute.starts_with(&run.cwd) {
            continue;
        }
        if !fs::symlink_metadata(&absolute).is_ok_and(|meta| meta.is_file()) {
            continue;
        }
        let Some(path) = absolute.to_str() else {
            continue;
        };
        input.push(json!({"type": "localImage", "path": path}));
    }
    input
}

pub struct Codex {
    settings: CodexSettings,
    tracker_secret: String,
    removed_env: Vec<String>,
    publisher: Option<Arc<Publisher>>,
}

struct Session<'a> {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    key: u64,
    secrets: &'a SecretRedactor,
    cwd: PathBuf,
    has_publisher: bool,
    thread_id: Option<String>,
    rate_limits: Option<serde_json::Map<String, Value>>,
    events: &'a mpsc::UnboundedSender<SessionEvent>,
    publication: PublicationSession,
}

impl Codex {
    pub fn new(settings: CodexSettings, tracker_secret: String) -> Self {
        Self {
            settings,
            tracker_secret,
            removed_env: Vec::new(),
            publisher: None,
        }
    }

    pub fn with_removed_env(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        if !name.is_empty() && !self.removed_env.contains(&name) {
            self.removed_env.push(name);
        }
        self
    }

    pub fn with_removed_envs(mut self, names: impl IntoIterator<Item = String>) -> Self {
        for name in names {
            self = self.with_removed_env(name);
        }
        self
    }

    pub fn with_publisher(mut self, publisher: impl Into<Arc<Publisher>>) -> Self {
        self.publisher = Some(publisher.into());
        self
    }
}

impl Agent for Codex {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        kind == AgentKind::Codex && self.publisher.is_some()
    }

    fn run(
        &self,
        run: Run,
        mut stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let settings = self.settings.clone();
        let tracker_secret = self.tracker_secret.clone();
        let removed_env = self.removed_env.clone();
        let publisher = self.publisher.clone();
        async move {
            let mut run = run;
            run.apply_prepared_prompt();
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
                    && !removed_env.iter().any(|secret| secret == name)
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
                secrets: &run.secrets,
                cwd: run.cwd.clone(),
                has_publisher: publisher.is_some(),
                thread_id: None,
                rate_limits: None,
                events: &events,
                publication: PublicationSession::default(),
            };
            let result = tokio::select! {
                biased;
                _ = stop.wait_for(|requested| *requested) => Outcome::Cancelled,
                result = session.execute(&settings, &run, publisher.as_deref()) => {
                    result.map_or_else(|outcome| outcome, |()| Outcome::Completed)
                }
            };
            let handed_off = session
                .publication
                .take_outcome(result == Outcome::Completed);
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
            .unwrap_or_else(|| self.activity_event(&message));
        if let SessionEvent::Metrics {
            rate_limits: Some(limits),
            ..
        } = &event
        {
            self.rate_limits = Some(limits.clone());
        }
        let _ = self.events.send(event);
        Ok(message)
    }

    fn activity_event(&self, message: &Value) -> SessionEvent {
        let mut activity = message.clone();
        if let Some(params) = activity.get_mut("params") {
            self.secrets.redact_fields(params);
        }
        let (step, turn_summary) = extract_activity(&activity, &self.cwd, self.has_publisher);
        SessionEvent::Activity {
            key: self.key,
            step,
            turn_summary,
        }
    }

    fn quota_error(&self, error: &Value) -> Option<Outcome> {
        match error["codexErrorInfo"].as_str()? {
            "usageLimitExceeded" => {}
            "apiKeySpendLimitExceeded"
            | "projectSpendLimitExceeded"
            | "organizationSpendLimitExceeded" => {
                return Some(Outcome::QuotaExhausted(None));
            }
            _ => return None,
        }
        let reset = self.rate_limits.as_ref().and_then(|limits| {
            ["primary", "secondary"]
                .into_iter()
                .filter_map(|name| limits.get(name))
                .filter(|window| {
                    window
                        .get("usedPercent")
                        .or_else(|| window.get("used_percent"))
                        .and_then(Value::as_f64)
                        .is_some_and(|percent| percent >= 100.0)
                })
                .filter_map(|window| {
                    window
                        .get("resetsAt")
                        .or_else(|| window.get("resets_at"))?
                        .as_i64()
                })
                .filter_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
                .max()
        });
        Some(Outcome::QuotaExhausted(reset))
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
                    return message.get("result").cloned().ok_or_else(|| {
                        let error = &message["error"];
                        self.quota_error(&error["data"])
                            .unwrap_or(Outcome::Permanent("agent_request_rejected"))
                            .with_detail(
                                codex_error_message(error)
                                    .and_then(|text| self.secrets.excerpt(text)),
                            )
                    });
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
        let approval_policy = settings
            .approval_policy
            .clone()
            .unwrap_or_else(|| json!("never"));
        let thread_sandbox = settings
            .thread_sandbox
            .as_deref()
            .unwrap_or("workspace-write");
        let mut thread_params = json!({
            "cwd": cwd,
            "approvalPolicy": approval_policy,
            "sandbox": thread_sandbox,
            "ephemeral": true
        });
        if let Some(model) = &settings.model {
            thread_params["model"] = json!(model);
        }
        let mut writable_roots = vec![run.cwd.clone()];
        if let Some(publisher) = publisher {
            let mut tools = vec![Publisher::tool_spec()];
            if publisher.review_enabled() {
                let [feedback, mut handoff] = Publisher::review_tool_specs();
                if run.review_target.is_some() {
                    tools.clear();
                    handoff["description"] =
                        json!("Submit the independent review for this commit to Meloetta.");
                    handoff["inputSchema"]["properties"]["verdict"] =
                        json!({"type":"string","enum":["approve","changes_requested"]});
                    handoff["inputSchema"]["properties"]["observations"] = json!({"type":"string"});
                    handoff["inputSchema"]["required"] =
                        json!(["commit", "verdict", "observations"]);
                }
                tools.extend([feedback, handoff]);
            }
            thread_params["dynamicTools"] = json!(tools);
            writable_roots.push(run.cwd.join(".git"));
        }
        let sandbox_policy = settings.turn_sandbox_policy.clone().unwrap_or_else(|| {
            json!({
                "type": "workspaceWrite",
                "writableRoots": writable_roots,
                "networkAccess": false,
                "excludeSlashTmp": true,
                "excludeTmpdirEnvVar": true
            })
        });
        let thread = self
            .request(json!(2), "thread/start", thread_params, read)
            .await?;
        let thread = thread["thread"]["id"]
            .as_str()
            .ok_or(Outcome::Permanent("agent_thread_missing"))?;
        self.thread_id = Some(thread.to_owned());
        for turn_number in 1..=run.max_turns {
            let prompt = if turn_number == 1 {
                run.prompt.as_str()
            } else {
                "Continue working on this issue from the current state."
            };
            let mut params = json!({
                "cwd": cwd,
                "threadId": thread,
                "approvalPolicy": approval_policy,
                "sandboxPolicy": sandbox_policy,
                "input": turn_input(run, prompt, turn_number)
            });
            if let Some(effort) = &settings.reasoning_effort {
                params["effort"] = json!(effort);
            }
            let turn = self
                .request(
                    json!(format!("turn-{turn_number}")),
                    "turn/start",
                    params,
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
            if self.publication.handed_off == Some(Outcome::ReviewReady) {
                return Ok(());
            }
            let (reply, refreshed) = oneshot::channel();
            self.events
                .send(SessionEvent::TurnCompleted {
                    key: self.key,
                    reply,
                })
                .map_err(|_| Outcome::Cancelled)?;
            let decision = refreshed.await.map_err(|_| Outcome::Cancelled)??;
            if decision == TurnDecision::Finish
                || self.publication.handed_off.is_some()
                || self.publication.review_retry.is_some()
            {
                break;
            }
        }
        self.publication
            .review_retry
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
        let mut diagnostic = None;
        loop {
            let message = timeout(silence, self.receive())
                .await
                .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
            let params = &message["params"];
            if message["method"] == "error"
                && message.get("id").is_none()
                && params["threadId"] == thread
                && params["turnId"] == turn
                && params["willRetry"].as_bool() == Some(false)
            {
                let error = &params["error"];
                if let Some(detail) =
                    codex_error_message(error).and_then(|text| self.secrets.excerpt(text))
                {
                    diagnostic = Some(detail);
                }
                if let Some(outcome) = self.quota_error(error) {
                    return Err(outcome.with_detail(diagnostic));
                }
            }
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
                    .publication
                    .call(publisher, run, self.events, tool, &params["arguments"])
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
                let outcome = match turn["status"].as_str() {
                    Some("completed") => Ok(()),
                    Some("interrupted") => Err(Outcome::Transient("agent_interrupted")),
                    Some("failed") if let Some(outcome) = self.quota_error(&turn["error"]) => {
                        Err(outcome)
                    }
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
                return outcome.map_err(|outcome| {
                    let detail = codex_error_message(&turn["error"])
                        .and_then(|text| self.secrets.excerpt(text))
                        .or(diagnostic);
                    outcome.with_detail(detail)
                });
            }
        }
    }
}

fn codex_error_message(error: &Value) -> Option<&str> {
    [&error["message"], &error["additionalDetails"], error]
        .into_iter()
        .find_map(|value| value.as_str().filter(|text| !text.trim().is_empty()))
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

fn extract_activity(
    message: &Value,
    cwd: &Path,
    has_publisher: bool,
) -> (Option<ActivityStep>, Option<String>) {
    let Some(method) = message["method"].as_str() else {
        return (None, None);
    };
    let params = &message["params"];
    match method {
        "item/started" | "item/completed" => {
            let item = &params["item"];
            let is_started = method == "item/started";
            let status = if is_started {
                Some(ActivityStatus::Running)
            } else {
                Some(completed_item_status(item))
            };
            extract_item_activity(item, cwd, status, is_started)
        }
        "item/tool/call" => {
            let Some(tool) = params["tool"].as_str() else {
                return (None, None);
            };
            if has_publisher && matches!(tool, TOOL_NAME | FEEDBACK_TOOL | HANDOFF_TOOL) {
                return (None, None);
            }
            (
                ActivityStep::new(ActivityKind::Tool, tool, Some(ActivityStatus::Running)),
                None,
            )
        }
        "codex/event/exec_command_begin" | "codex/event/exec_command_end" => {
            let msg = &params["msg"];
            let status = if method == "codex/event/exec_command_begin" {
                ActivityStatus::Running
            } else if msg["exit_code"].as_i64().is_some_and(|code| code != 0) {
                ActivityStatus::Failed
            } else {
                ActivityStatus::Completed
            };
            let Some(command) = extract_command_text(&msg["command"]) else {
                return (None, None);
            };
            (command_step(&command, Some(status)), None)
        }
        "codex/event/patch_apply_begin" | "codex/event/patch_apply_end" => {
            let msg = &params["msg"];
            let status = if method == "codex/event/patch_apply_begin" {
                ActivityStatus::Running
            } else if msg["success"].as_bool() == Some(false) {
                ActivityStatus::Failed
            } else {
                ActivityStatus::Completed
            };
            let Some(summary) = extract_paths_summary(&msg["changes"], cwd) else {
                return (None, None);
            };
            (
                ActivityStep::new(ActivityKind::File, &summary, Some(status)),
                None,
            )
        }
        "codex/event/agent_message" | "codex/event/task_complete" => {
            let msg = &params["msg"];
            let text = msg["message"]
                .as_str()
                .or_else(|| msg["last_agent_message"].as_str());
            let Some(text) = text else {
                return (None, None);
            };
            let step =
                ActivityStep::new(ActivityKind::Message, text, Some(ActivityStatus::Completed));
            let summary = sanitize_turn_summary(text);
            (step, summary)
        }
        "codex/event/agent_reasoning" => {
            let Some(text) = params["msg"]["text"].as_str() else {
                return (None, None);
            };
            (
                ActivityStep::new(ActivityKind::Thinking, text, Some(ActivityStatus::Running)),
                None,
            )
        }
        "turn/completed" => {
            let turn = &params["turn"];
            let text = turn["summary"]
                .as_str()
                .or_else(|| turn["message"].as_str())
                .or_else(|| turn["output"].as_str());
            let summary = text.and_then(sanitize_turn_summary);
            (None, summary)
        }
        _ => (None, None),
    }
}

fn completed_item_status(item: &Value) -> ActivityStatus {
    match item["status"].as_str() {
        Some("failed" | "declined" | "error" | "interrupted") => ActivityStatus::Failed,
        _ if item["exitCode"]
            .as_i64()
            .or_else(|| item["exit_code"].as_i64())
            .is_some_and(|code| code != 0) =>
        {
            ActivityStatus::Failed
        }
        _ => ActivityStatus::Completed,
    }
}

fn extract_item_activity(
    item: &Value,
    cwd: &Path,
    status: Option<ActivityStatus>,
    is_started: bool,
) -> (Option<ActivityStep>, Option<String>) {
    let Some(kind) = item["type"].as_str() else {
        return (None, None);
    };
    match kind {
        "commandExecution" | "command_execution" => {
            let command = extract_command_text(&item["command"])
                .or_else(|| extract_command_text(&item["parsedCmd"]))
                .or_else(|| extract_command_text(&item["cmd"]));
            let step = command.and_then(|cmd| command_step(&cmd, status));
            (step, None)
        }
        "fileChange" | "file_change" => {
            let summary = extract_paths_summary(&item["changes"], cwd).or_else(|| {
                item["path"]
                    .as_str()
                    .or_else(|| item["file"].as_str())
                    .and_then(|path| relative_path_summary(path, Some(cwd)))
            });
            let step =
                summary.and_then(|text| ActivityStep::new(ActivityKind::File, &text, status));
            (step, None)
        }
        "mcpToolCall" | "mcp_tool_call" | "toolCall" | "tool_call" | "dynamicToolCall"
        | "dynamic_tool_call" => {
            let tool = item["tool"].as_str().or_else(|| item["name"].as_str());
            let label = match (item["server"].as_str(), tool) {
                (Some(server), Some(tool)) if !server.is_empty() && !tool.is_empty() => {
                    Some(format!("{server}/{tool}"))
                }
                (_, Some(tool)) if !tool.is_empty() => Some(tool.to_owned()),
                _ => None,
            };
            let step = label.and_then(|name| ActivityStep::new(ActivityKind::Tool, &name, status));
            (step, None)
        }
        "webSearch" | "web_search" => {
            let label = item["query"].as_str().unwrap_or("web_search");
            (ActivityStep::new(ActivityKind::Tool, label, status), None)
        }
        "reasoning" | "thinking" => {
            let text = extract_text_blocks(&item["summary"])
                .or_else(|| item["text"].as_str().map(str::to_owned))
                .unwrap_or_else(|| "Réflexion".into());
            (
                ActivityStep::new(ActivityKind::Thinking, &text, status),
                None,
            )
        }
        "agentMessage" | "agent_message" | "message" => {
            let text = item["text"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| extract_text_blocks(&item["content"]));
            let Some(text) = text else {
                return (None, None);
            };
            let step = ActivityStep::new(ActivityKind::Message, &text, status);
            let summary = if is_started {
                None
            } else {
                sanitize_turn_summary(&text)
            };
            (step, summary)
        }
        _ => (None, None),
    }
}

fn command_step(command: &str, status: Option<ActivityStatus>) -> Option<ActivityStep> {
    if let Some(tool) = extract_agent_tool_name(command) {
        return ActivityStep::new(ActivityKind::Tool, tool, status);
    }
    ActivityStep::new(ActivityKind::Command, command, status)
}

fn extract_command_text(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_owned());
    }
    if let Some(parts) = value.as_array() {
        let joined = parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        let trimmed = joined.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_owned());
    }
    None
}

fn extract_paths_summary(value: &Value, cwd: &Path) -> Option<String> {
    let mut paths = Vec::new();
    match value {
        Value::Array(items) => {
            for item in items {
                let raw = item
                    .as_str()
                    .or_else(|| item["path"].as_str())
                    .or_else(|| item["file"].as_str());
                if let Some(rel) = raw.and_then(|path| relative_path_summary(path, Some(cwd)))
                    && !paths.contains(&rel)
                {
                    paths.push(rel);
                }
            }
        }
        Value::Object(map) => {
            for key in map.keys() {
                if let Some(rel) = relative_path_summary(key, Some(cwd))
                    && !paths.contains(&rel)
                {
                    paths.push(rel);
                }
            }
        }
        _ => {}
    }
    format_path_list(&paths)
}

fn format_path_list(paths: &[String]) -> Option<String> {
    match paths {
        [] => None,
        [only] => Some(only.clone()),
        [first, second] => Some(format!("{first}, {second}")),
        [first, rest @ ..] => Some(format!("{first} (+{} autres)", rest.len())),
    }
}

fn extract_text_blocks(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return (!text.trim().is_empty()).then(|| text.to_owned());
    }
    if let Some(items) = value.as_array() {
        let joined = items
            .iter()
            .filter_map(|item| item.as_str().or_else(|| item["text"].as_str()))
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        return (!joined.is_empty()).then_some(joined);
    }
    None
}
