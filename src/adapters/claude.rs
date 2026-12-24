use crate::{
    adapters::{
        github::publish::{PublicationSession, Publisher},
        publication, resolve_executable, terminate,
    },
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, ErrorDetail, Outcome, Run,
        SecretRedactor, SessionEvent, TokenUsage, extract_agent_tool_name, relative_path_summary,
        sanitize_summary, sanitize_turn_summary,
    },
    workflow::{AgentKind, ClaudeSettings},
};
use serde_json::Value;
use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

#[derive(Clone)]
pub struct Claude {
    executable: PathBuf,
    tracker_secret: Arc<str>,
    removed_env: Vec<String>,
    turn_timeout: Duration,
    model: Option<Arc<str>>,
    reasoning_effort: Option<Arc<str>>,
    permission_mode: Option<Arc<str>>,
    publisher: Option<Arc<Publisher>>,
}

impl Claude {
    pub fn new(settings: &ClaudeSettings, tracker_secret: &str) -> Result<Self, String> {
        let path = &settings.executable;
        Ok(Self {
            executable: resolve_executable(path).ok_or_else(|| {
                format!(
                    "Claude executable is unavailable (claude.executable): {}",
                    path.display()
                )
            })?,
            tracker_secret: tracker_secret.into(),
            removed_env: Vec::new(),
            turn_timeout: Duration::from_millis(settings.turn_timeout_ms),
            model: settings.model.as_deref().map(Arc::from),
            reasoning_effort: settings.reasoning_effort.as_deref().map(Arc::from),
            permission_mode: settings.permission_mode.as_deref().map(Arc::from),
            publisher: None,
        })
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

    fn command(&self, cwd: &Path) -> Command {
        let mut command = Command::new(&self.executable);
        command.args([
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
        ]);
        if let Some(model) = &self.model {
            command.args(["--model", model]);
        }
        if let Some(effort) = self.reasoning_effort.as_deref() {
            command.args(["--effort", effort]);
        }
        if let Some(mode) = &self.permission_mode {
            command.args(["--permission-mode", mode]);
        }
        command
            .current_dir(cwd)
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
            "LOGNAME",
            "LANG",
            "LC_ALL",
            "TERM",
            "ANTHROPIC_API_KEY",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "CLAUDE_CONFIG_DIR",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
            "NODE_EXTRA_CA_CERTS",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            if name != &*self.tracker_secret
                && !self.removed_env.iter().any(|secret| secret == name)
                && let Some(value) = env::var_os(name)
            {
                command.env(name, value);
            }
        }
        command
    }
}

impl Agent for Claude {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        kind == AgentKind::Claude && self.publisher.is_some()
    }

    fn run(
        &self,
        mut run: Run,
        mut stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let agent = self.clone();
        async move {
            run.apply_prepared_prompt();
            if *stop.borrow() {
                return Outcome::Cancelled;
            }
            if !run.cwd.is_absolute() || run.cwd.canonicalize().ok().as_ref() != Some(&run.cwd) {
                return Outcome::Permanent("invalid_session_directory");
            }

            let channel = if let Some(publisher) = &agent.publisher {
                match publication::Channel::open("Claude", publisher.review_enabled()) {
                    Ok((channel, instructions)) => {
                        run.prompt.push_str("\n\n");
                        run.prompt.push_str(&instructions);
                        Some((channel, publisher))
                    }
                    Err(error) => {
                        tracing::warn!(event = "publication_channel_failed", issue_id = %run.ticket.id,
                            issue_identifier = %run.ticket.identifier, %error);
                        return Outcome::Permanent("claude_publication_channel_unavailable");
                    }
                }
            } else {
                None
            };
            let Ok(mut child) = agent.command(&run.cwd).spawn() else {
                return Outcome::Permanent("claude_executable_unavailable");
            };
            let mut publication = PublicationSession::default();
            let exchange = async {
                let conversation = exchange(&mut child, &run, &events);
                if let Some((channel, publisher)) = &channel {
                    tokio::select! {
                        result = conversation => result,
                        result = channel.serve(publisher, &mut publication, &run, &events) => {
                            tracing::warn!(event = "publication_channel_failed", issue_id = %run.ticket.id,
                                issue_identifier = %run.ticket.identifier, error = ?result.err());
                            Err(Outcome::Transient("claude_publication_channel_unavailable"))
                        }
                    }
                } else {
                    conversation.await
                }
            };
            let result = tokio::select! {
                biased;
                _ = stop.wait_for(|requested| *requested) => Err(Outcome::Cancelled),
                result = timeout(agent.turn_timeout, exchange) => {
                    result.unwrap_or(Err(Outcome::Transient("claude_turn_timeout")))
                }
            };
            drop(channel);
            if result.is_err() {
                let _ = terminate(&mut child).await;
            }
            if let Some(outcome) = publication.take_outcome(result.is_ok()) {
                return outcome;
            }
            if let Err(outcome) = result {
                return outcome;
            }
            let completed = if agent.publisher.is_some() {
                if let Some(reason) = publication.review_retry {
                    Outcome::Transient(reason)
                } else if publication.publication_requested {
                    Outcome::Transient("claude_publication_pending")
                } else {
                    Outcome::PublicationPending
                }
            } else {
                Outcome::LocalHandoff
            };
            let (reply, refreshed) = oneshot::channel();
            if events
                .send(SessionEvent::TurnCompleted {
                    key: run.key,
                    reply,
                })
                .is_err()
            {
                return Outcome::Cancelled;
            }
            tokio::select! {
                biased;
                _ = stop.wait_for(|requested| *requested) => Outcome::Cancelled,
                result = refreshed => match result {
                    Ok(Ok(_)) => completed,
                    Ok(Err(ref outcome)) if completed == Outcome::LocalHandoff
                        && matches!(outcome.classification(), Outcome::Transient(_)) => completed,
                    Ok(Err(outcome)) => outcome,
                    Err(_) => Outcome::Cancelled,
                }
            }
        }
    }
}

async fn exchange(
    child: &mut Child,
    run: &Run,
    events: &mpsc::UnboundedSender<SessionEvent>,
) -> Result<(), Outcome> {
    let mut stdin = child.stdin.take().expect("piped stdin");
    let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
    let stderr = BufReader::new(child.stderr.take().expect("piped stderr"));
    let (prompt, mut stream, diagnostics) = tokio::try_join!(
        async move {
            let result = stdin.write_all(run.prompt.as_bytes()).await;
            drop(stdin);
            Ok(result)
        },
        read_stream(stdout, run, events),
        read_diagnostics(stderr, &run.secrets),
    )?;
    let status = child
        .wait()
        .await
        .map_err(|_| Outcome::Transient("claude_wait_failed"))?;
    if let Some(diagnostics) = diagnostics
        && (!status.success() || !stream.result || stream.failure.is_some())
    {
        Failure::keep(&mut stream.failure, diagnostics);
    }
    if let Some(failure) = stream.failure {
        failure.emit(run.key, events);
        return Err(failure.kind.outcome().with_detail(failure.detail));
    }
    if prompt.is_err() {
        return Err(Outcome::Transient("claude_prompt_write_failed"));
    }
    if !status.success() {
        return Err(Outcome::Transient("claude_exit_failed"));
    }
    if !stream.result {
        return Err(Outcome::Transient("claude_missing_result"));
    }
    Ok(())
}

async fn read_line(
    reader: &mut (impl AsyncBufRead + Unpin),
    buffer: &mut Vec<u8>,
) -> Result<bool, Outcome> {
    const MAX_LINE: u64 = 10 * 1024 * 1024;
    buffer.clear();
    let size = reader
        .take(MAX_LINE + 1)
        .read_until(b'\n', buffer)
        .await
        .map_err(|_| Outcome::Transient("claude_read_failed"))?;
    if size as u64 > MAX_LINE {
        return Err(Outcome::Permanent("claude_invalid_frame"));
    }
    Ok(size != 0)
}

#[derive(Default)]
struct Stream {
    started: bool,
    result: bool,
    failure: Option<Failure>,
    tools: HashMap<String, ActivityStep>,
    last_message: Option<String>,
}

async fn read_stream(
    mut stdout: impl AsyncBufRead + Unpin,
    run: &Run,
    events: &mpsc::UnboundedSender<SessionEvent>,
) -> Result<Stream, Outcome> {
    let mut stream = Stream::default();
    let mut buffer = Vec::new();
    while read_line(&mut stdout, &mut buffer).await? {
        if buffer.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let frame: Value = serde_json::from_slice(&buffer)
            .map_err(|_| Outcome::Permanent("claude_invalid_json"))?;
        let kind = frame["type"]
            .as_str()
            .ok_or(Outcome::Permanent("claude_invalid_frame"))?;
        stream.frame(kind, &frame, run, events);
    }
    Ok(stream)
}

impl Stream {
    fn frame(
        &mut self,
        kind: &str,
        frame: &Value,
        run: &Run,
        events: &mpsc::UnboundedSender<SessionEvent>,
    ) {
        let key = run.key;
        if !self.started
            && let Some(session_id) = frame["session_id"]
                .as_str()
                .and_then(|id| sanitize_summary(id, 200))
        {
            self.started = true;
            let _ = events.send(SessionEvent::Started { key, session_id });
        }
        let _ = events.send(SessionEvent::activity(key));
        match kind {
            "assistant" => {
                let blocks = frame["message"]["content"].as_array();
                if let Some(error) = frame["error"].as_str() {
                    let detail = blocks
                        .into_iter()
                        .flatten()
                        .find_map(|block| block["text"].as_str());
                    let failure = Failure::new(
                        classify(error, detail, frame),
                        detail.or(Some(error)),
                        &run.secrets,
                    );
                    Failure::keep(&mut self.failure, failure);
                } else {
                    for block in blocks.into_iter().flatten() {
                        self.assistant_block(block, run, events);
                    }
                }
            }
            "user" => {
                for block in frame["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_result"
                        && let Some(id) = block["tool_use_id"].as_str()
                        && let Some(mut step) = self.tools.remove(id)
                    {
                        let status = if block["is_error"] == true {
                            ActivityStatus::Failed
                        } else {
                            ActivityStatus::Completed
                        };
                        if let Some(updated) =
                            ActivityStep::new(step.kind, &step.summary, Some(status))
                        {
                            step = updated;
                        }
                        let _ = events.send(SessionEvent::activity_step(key, step));
                    }
                }
            }
            "rate_limit_event" => {
                let info = &frame["rate_limit_info"];
                if info["status"] == "rejected" {
                    Failure::keep(
                        &mut self.failure,
                        Failure::new(
                            FailureKind::Quota(quota_deadline(info, None)),
                            None,
                            &run.secrets,
                        ),
                    );
                }
            }
            "system" if frame["subtype"] == "permission_denied" => {
                let detail = frame["tool_name"]
                    .as_str()
                    .map(|name| format!("Action refusée : {name}"));
                Failure::keep(
                    &mut self.failure,
                    Failure::new(FailureKind::Permission, detail.as_deref(), &run.secrets),
                );
            }
            "auth_status" if frame["error"].is_string() => {
                Failure::keep(
                    &mut self.failure,
                    Failure::new(
                        FailureKind::Authentication,
                        frame["error"].as_str(),
                        &run.secrets,
                    ),
                );
            }
            "error" => {
                let error = &frame["error"];
                let code = error["type"]
                    .as_str()
                    .or_else(|| frame["subtype"].as_str())
                    .unwrap_or_default();
                let detail = error["message"]
                    .as_str()
                    .or_else(|| error.as_str())
                    .or_else(|| frame["message"].as_str());
                Failure::keep(
                    &mut self.failure,
                    Failure::new(classify(code, detail, frame), detail, &run.secrets),
                );
            }
            "result" => self.result(frame, run, events),
            _ => {}
        }
    }

    fn assistant_block(
        &mut self,
        block: &Value,
        run: &Run,
        events: &mpsc::UnboundedSender<SessionEvent>,
    ) {
        let mut activity = block.clone();
        run.secrets.redact_fields(&mut activity);
        let step = match block["type"].as_str() {
            Some("tool_use") => tool_step(&activity, &run.cwd),
            Some("text") => activity["text"].as_str().and_then(|text| {
                self.last_message = Some(text.to_owned());
                ActivityStep::new(ActivityKind::Message, text, Some(ActivityStatus::Completed))
            }),
            Some("thinking" | "redacted_thinking") => ActivityStep::new(
                ActivityKind::Thinking,
                "Réflexion",
                Some(ActivityStatus::Running),
            ),
            _ => None,
        };
        if let Some(step) = step {
            if step.status == Some(ActivityStatus::Running)
                && let Some(id) = block["id"].as_str()
            {
                self.tools.insert(id.to_owned(), step.clone());
            }
            let _ = events.send(SessionEvent::activity_step(run.key, step));
        }
    }

    fn result(&mut self, frame: &Value, run: &Run, events: &mpsc::UnboundedSender<SessionEvent>) {
        let key = run.key;
        let subtype = frame["subtype"].as_str().unwrap_or_default();
        let summary = frame["result"].as_str();
        let errors = frame["errors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        let denied = frame["permission_denials"]
            .as_array()
            .and_then(|items| items.first());
        self.result = true;

        let usage = token_usage(&frame["usage"]);
        if !usage.is_empty() {
            let _ = events.send(SessionEvent::Metrics {
                key,
                usage,
                rate_limits: None,
            });
        }
        if let Some(ms) = frame["duration_ms"].as_u64() {
            let _ = events.send(SessionEvent::ReportedDuration {
                key,
                duration: Duration::from_millis(ms),
            });
        }

        if let Some(denied) = denied {
            let tool = denied["tool_name"].as_str().unwrap_or("outil");
            let detail = format!("Action refusée : {tool}");
            Failure::keep(
                &mut self.failure,
                Failure::new(
                    FailureKind::Permission,
                    summary.or(Some(&detail)),
                    &run.secrets,
                ),
            );
        }
        if subtype != "success"
            || frame["is_error"] == true
            || frame["api_error_status"]
                .as_u64()
                .is_some_and(|status| status >= 400)
        {
            for detail in errors.chain(summary).map(Some).chain([None]) {
                let kind = classify(subtype, detail, frame);
                Failure::keep(&mut self.failure, Failure::new(kind, detail, &run.secrets));
            }
        } else if self.failure.is_none()
            && let Some(summary) =
                summary.and_then(|text| sanitize_turn_summary(&run.secrets.redact(text)))
        {
            let repeats = self.last_message.as_deref().is_some_and(|previous| {
                sanitize_turn_summary(previous).as_deref() == Some(summary.as_str())
            });
            let step = if repeats {
                None
            } else {
                ActivityStep::new(
                    ActivityKind::Message,
                    &summary,
                    Some(ActivityStatus::Completed),
                )
            };
            let _ = events.send(SessionEvent::activity_summary(key, step, summary));
        }
    }
}

fn tool_step(block: &Value, cwd: &Path) -> Option<ActivityStep> {
    let name = block["name"].as_str()?;
    let status = Some(ActivityStatus::Running);
    let input = &block["input"];
    if name == "Bash"
        && let Some(command) = input["command"].as_str()
    {
        return match extract_agent_tool_name(command) {
            Some(tool) => ActivityStep::new(ActivityKind::Tool, tool, status),
            None => ActivityStep::new(ActivityKind::Command, command, status),
        };
    }
    if matches!(
        name,
        "Read" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "Glob" | "Grep"
    ) && let Some(path) = ["file_path", "notebook_path", "path"]
        .into_iter()
        .find_map(|key| {
            input[key]
                .as_str()
                .and_then(|path| relative_path_summary(path, Some(cwd)))
        })
    {
        return ActivityStep::new(ActivityKind::File, &path, status);
    }
    ActivityStep::new(ActivityKind::Tool, name, status)
}

fn token_usage(usage: &Value) -> TokenUsage {
    let input_tokens = [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
    ]
    .into_iter()
    .filter_map(|field| usage[field].as_u64())
    .reduce(u64::saturating_add);
    let output_tokens = usage["output_tokens"].as_u64();
    let total_tokens = usage["total_tokens"]
        .as_u64()
        .or_else(|| Some(input_tokens?.saturating_add(output_tokens?)));
    TokenUsage {
        input_tokens,
        output_tokens,
        total_tokens,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FailureKind {
    Exit,
    Result,
    Timeout,
    Permission,
    Quota(Option<OffsetDateTime>),
    Authentication,
}

impl FailureKind {
    fn outcome(self) -> Outcome {
        match self {
            Self::Exit => Outcome::Transient("claude_exit_failed"),
            Self::Result => Outcome::Transient("claude_result_failed"),
            Self::Timeout => Outcome::Transient("claude_turn_timeout"),
            Self::Permission => Outcome::Permanent("claude_permission_denied"),
            Self::Quota(reset) => Outcome::QuotaExhausted(reset),
            Self::Authentication => Outcome::Permanent("claude_authentication_required"),
        }
    }
}

struct Failure {
    kind: FailureKind,
    detail: Option<ErrorDetail>,
}

impl Failure {
    fn new(kind: FailureKind, detail: Option<&str>, secrets: &SecretRedactor) -> Self {
        Self {
            kind,
            detail: detail.and_then(|text| secrets.excerpt(text)),
        }
    }

    fn keep(slot: &mut Option<Self>, mut next: Self) {
        let Some(current) = slot else {
            *slot = Some(next);
            return;
        };
        if let (FailureKind::Quota(a), FailureKind::Quota(b)) = (current.kind, next.kind) {
            current.kind = FailureKind::Quota(a.or(b));
            if current.detail.is_none() {
                current.detail = next.detail;
            }
        } else if next.kind > current.kind
            || (next.kind == current.kind && current.detail.is_none() && next.detail.is_some())
        {
            if next.detail.is_none() && current.kind == FailureKind::Result {
                next.detail = current.detail.take();
            }
            *current = next;
        }
    }

    fn emit(&self, key: u64, events: &mpsc::UnboundedSender<SessionEvent>) {
        if let Some(detail) = &self.detail {
            let step = ActivityStep::new(
                ActivityKind::Lifecycle,
                detail.as_str(),
                Some(ActivityStatus::Failed),
            );
            let _ = events.send(SessionEvent::activity_summary(
                key,
                step,
                detail.as_str().to_owned(),
            ));
        }
    }
}

async fn read_diagnostics(
    mut stderr: impl AsyncBufRead + Unpin,
    secrets: &SecretRedactor,
) -> Result<Option<Failure>, Outcome> {
    let mut buffer = Vec::new();
    let mut failure = None;
    while read_line(&mut stderr, &mut buffer).await? {
        let line = String::from_utf8_lossy(&buffer);
        let kind = classify("", Some(&line), &Value::Null);
        if kind != FailureKind::Result || !line.trim().is_empty() {
            let kind = if kind == FailureKind::Result {
                FailureKind::Exit
            } else {
                kind
            };
            Failure::keep(&mut failure, Failure::new(kind, Some(&line), secrets));
        }
    }
    Ok(failure)
}

fn classify(code: &str, detail: Option<&str>, frame: &Value) -> FailureKind {
    let message = detail.unwrap_or_default().to_ascii_lowercase();
    let status = frame["api_error_status"].as_u64();
    let mentions = |words: &[&str]| words.iter().any(|word| message.contains(word));
    if status == Some(401)
        || matches!(
            code,
            "authentication_failed" | "authentication_error" | "cloud_credential_error"
        )
        || mentions(&[
            "not logged in",
            "please run /login",
            "claude auth login",
            "invalid api key",
            "authentication failed",
            "api error: 401",
            "oauth token has expired",
            "login expired",
            "login reached its time limit",
        ])
    {
        FailureKind::Authentication
    } else if matches!(code, "rate_limit" | "rate_limit_error" | "quota_exhausted")
        || status == Some(429)
        || mentions(&[
            "usage limit reached",
            "hit your limit",
            "quota exceeded",
            "quota exhausted",
            "rate limit exceeded",
            "rate_limit_error",
            "api error: 429",
            "too many requests",
        ])
    {
        FailureKind::Quota(quota_deadline(frame, detail))
    } else if matches!(
        code,
        "permission_denied" | "permission_error" | "oauth_org_not_allowed"
    ) || status == Some(403)
        || mentions(&["permission denied", "permission required", "api error: 403"])
    {
        FailureKind::Permission
    } else if matches!(status, Some(408 | 504))
        || matches!(code, "timeout" | "request_timeout")
        || mentions(&["request timed out", "request timeout"])
    {
        FailureKind::Timeout
    } else {
        FailureKind::Result
    }
}

fn quota_deadline(info: &Value, detail: Option<&str>) -> Option<OffsetDateTime> {
    ["resetsAt", "reset_at", "retry_at"]
        .into_iter()
        .find_map(|field| {
            let value = &info[field];
            value
                .as_i64()
                .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
                .or_else(|| {
                    value
                        .as_str()
                        .and_then(|text| OffsetDateTime::parse(text, &Rfc3339).ok())
                })
        })
        .or_else(|| {
            detail?.split_whitespace().find_map(|word| {
                OffsetDateTime::parse(
                    word.trim_matches(|c| matches!(c, '(' | ')' | '[' | ']' | ',' | '.')),
                    &Rfc3339,
                )
                .ok()
            })
        })
}
