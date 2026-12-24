use crate::{
    adapters::{
        github::publish::{PublicationSession, Publisher},
        publication, resolve_executable, terminate,
    },
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, Diagnostic, Outcome, Run,
        SecretRedactor, SessionEvent, TokenUsage, extract_agent_tool_name, relative_path_summary,
        sanitize_turn_summary,
    },
    workflow::{AgentKind, GrokSettings},
};
use serde_json::Value;
use std::{
    env,
    fs::Permissions,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, BufReader},
    process::{Child, Command},
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

#[derive(Clone)]
pub struct Grok {
    executable: PathBuf,
    tracker_secret: Arc<str>,
    removed_env: Vec<String>,
    turn_timeout: Duration,
    model: Option<Arc<str>>,
    reasoning_effort: Option<Arc<str>>,
    permission_mode: Option<Arc<str>>,
    sandbox: Option<Arc<str>>,
    publisher: Option<Arc<Publisher>>,
}

impl Grok {
    pub fn new(settings: &GrokSettings, tracker_secret: &str) -> Result<Self, String> {
        let path = &settings.executable;
        Ok(Self {
            executable: resolve_executable(path).ok_or_else(|| {
                format!(
                    "Grok executable is unavailable (grok.executable): {}",
                    path.display()
                )
            })?,
            tracker_secret: tracker_secret.into(),
            removed_env: Vec::new(),
            turn_timeout: Duration::from_millis(settings.turn_timeout_ms),
            model: settings.model.as_deref().map(Arc::from),
            reasoning_effort: settings.reasoning_effort.as_deref().map(Arc::from),
            permission_mode: settings.permission_mode.as_deref().map(Arc::from),
            sandbox: settings.sandbox.as_deref().map(Arc::from),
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

    fn command(&self, cwd: &Path, prompt_file: &Path) -> Command {
        let mut command = Command::new(&self.executable);
        command
            .arg("--prompt-file")
            .arg(prompt_file)
            .args(["--output-format", "stream-json"])
            .arg("--cwd")
            .arg(cwd)
            .arg("--no-memory");
        if let Some(model) = &self.model {
            command.args(["--model", &**model]);
        }
        if let Some(effort) = self.reasoning_effort.as_deref() {
            command.args(["--reasoning-effort", effort]);
        }
        if let Some(permission_mode) = &self.permission_mode {
            command.args(["--permission-mode", &**permission_mode]);
        }
        if let Some(sandbox) = &self.sandbox {
            command.args(["--sandbox", &**sandbox]);
        }
        command
            .current_dir(cwd)
            .env_clear()
            .stdin(Stdio::null())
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
            "GROK_HOME",
            "XAI_API_KEY",
            "GROK_SANDBOX",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
        ] {
            if name != &*self.tracker_secret
                && !self.removed_env.iter().any(|secret| secret == name)
                && !(self.sandbox.is_some() && name == "GROK_SANDBOX")
                && let Some(value) = env::var_os(name)
            {
                command.env(name, value);
            }
        }
        command
    }
}

fn write_prompt_file(prompt: &str) -> io::Result<tempfile::NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix("mlt-grok-prompt-")
        .suffix(".txt")
        .permissions(Permissions::from_mode(0o600))
        .tempfile()?;
    file.write_all(prompt.as_bytes())?;
    file.flush()?;
    Ok(file)
}

impl Agent for Grok {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        kind == AgentKind::Grok && self.publisher.is_some()
    }

    fn run(
        &self,
        run: Run,
        mut stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let agent = self.clone();
        async move {
            let mut run = run;
            run.apply_prepared_prompt();
            if *stop.borrow() {
                return Outcome::Cancelled;
            }
            if !run.cwd.is_absolute() || run.cwd.canonicalize().ok().as_ref() != Some(&run.cwd) {
                return Outcome::Permanent("invalid_session_directory");
            }
            let channel = if let Some(publisher) = &agent.publisher {
                match publication::Channel::open("Grok", publisher.review_enabled()) {
                    Ok((channel, instructions)) => {
                        run.prompt.push_str("\n\n");
                        run.prompt.push_str(&instructions);
                        Some((channel, publisher))
                    }
                    Err(error) => {
                        tracing::warn!(
                            event = "publication_channel_failed",
                            issue_id = %run.ticket.id,
                            issue_identifier = %run.ticket.identifier,
                            %error
                        );
                        return Outcome::Permanent("grok_publication_channel_unavailable");
                    }
                }
            } else {
                None
            };
            let prompt_file = match write_prompt_file(&run.prompt) {
                Ok(file) => file,
                Err(error) => {
                    tracing::warn!(
                        event = "grok_prompt_file_failed",
                        issue_id = %run.ticket.id,
                        issue_identifier = %run.ticket.identifier,
                        %error
                    );
                    return Outcome::Permanent("grok_prompt_file_unavailable");
                }
            };
            let Ok(mut child) = agent.command(&run.cwd, prompt_file.path()).spawn() else {
                return Outcome::Permanent("grok_executable_unavailable");
            };
            let mut publication = PublicationSession::default();
            let exchange = async {
                let conversation = exchange(&mut child, &run, &events);
                if let Some((channel, publisher)) = &channel {
                    tokio::select! {
                        result = conversation => result,
                        result = channel.serve(publisher, &mut publication, &run, &events) => {
                            tracing::warn!(
                                event = "publication_channel_failed",
                                issue_id = %run.ticket.id,
                                issue_identifier = %run.ticket.identifier,
                                error = ?result.err()
                            );
                            Err(Outcome::Transient("grok_publication_channel_unavailable"))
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
                    result.unwrap_or(Err(Outcome::Transient("grok_turn_timeout")))
                }
            };
            drop(channel);
            if result.is_err() {
                let _ = terminate(&mut child).await;
            }
            drop(prompt_file);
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
                    Outcome::Transient("grok_publication_pending")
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
                    // A tracker read failure after local success cannot undo the work.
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
    let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
    let stderr = BufReader::new(child.stderr.take().expect("piped stderr"));
    let (stream, diagnostics) = tokio::join!(
        read_stream(stdout, run.key, &run.cwd, &run.secrets, events),
        read_diagnostics(stderr, &run.secrets),
    );
    let status = child
        .wait()
        .await
        .map_err(|_| Outcome::Transient("grok_wait_failed"))?;
    let diagnostics = diagnostics?;
    let diagnostic_kind = diagnostics.as_ref().map(|diagnostic| diagnostic.kind);
    let stream_kind = stream.as_ref().err().map(Outcome::classification);
    let prefer_diagnostics = match (diagnostic_kind, stream_kind) {
        (Some(Blockage::Permission | Blockage::Authentication), _) => true,
        (Some(Blockage::Quota(reset)), Some(Outcome::QuotaExhausted(stream_reset))) => {
            reset > *stream_reset
        }
        (Some(Blockage::Quota(_)), error) => !matches!(
            error,
            Some(Outcome::Permanent(
                "grok_permission_denied" | "grok_authentication_required"
            ))
        ),
        (Some(_), None) => true,
        (Some(_), Some(Outcome::Transient("grok_missing_result"))) => true,
        _ => false,
    };
    if prefer_diagnostics {
        return Err(diagnostics
            .expect("selected diagnostic")
            .outcome(Blockage::outcome));
    }
    if let Err(outcome) = stream {
        return Err(outcome.with_detail(diagnostics.and_then(|diagnostic| diagnostic.detail)));
    }
    if !status.success() {
        return Err(Outcome::Transient("grok_exit_failed"));
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Blockage {
    Failure,
    Quota(Option<OffsetDateTime>),
    Permission,
    Authentication,
}

impl Blockage {
    fn outcome(self) -> Outcome {
        match self {
            Self::Authentication => Outcome::Permanent("grok_authentication_required"),
            Self::Permission => Outcome::Permanent("grok_permission_denied"),
            Self::Quota(reset) => Outcome::QuotaExhausted(reset),
            Self::Failure => Outcome::Transient("grok_diagnostic_error"),
        }
    }
}

fn blockage(text: &str) -> Option<Blockage> {
    let lowered = text.to_ascii_lowercase();
    if [
        "not signed in",
        "grok login",
        "authentication required",
        "authentication failed",
        "not authenticated",
        "login required",
        "not logged in",
        "please log in",
        "unauthenticated",
        "invalid api key",
        "invalid xai_api_key",
        "missing xai_api_key",
        "set the xai_api_key",
    ]
    .iter()
    .any(|phrase| lowered.contains(phrase))
    {
        Some(Blockage::Authentication)
    } else if [
        "permission required",
        "cannot ask for approval",
        "permission denied",
        "permission_denied",
        "requires approval",
        "requires user approval",
        "requires confirmation",
        "approval required",
        "approval denied",
        "denied by policy",
        "blocked by policy",
        "not allowed in headless",
        "soft-denied",
    ]
    .iter()
    .any(|phrase| lowered.contains(phrase))
        || ((lowered.contains("headless") || lowered.contains("non-interactive"))
            && (lowered.contains("denied") || lowered.contains("approval")))
    {
        Some(Blockage::Permission)
    } else if [
        "usage limit",
        "weekly limit",
        "credit limit",
        "spending limit",
        "run out of credits",
        "out of credits",
        "insufficient credits",
        "quota exhausted",
        "quota has been exhausted",
        "quota_exhausted",
        "quota exceeded",
        "quota_exceeded",
        "quota reached",
        "rate limit exceeded",
        "rate_limit_exceeded",
    ]
    .iter()
    .any(|phrase| lowered.contains(phrase))
    {
        Some(Blockage::Quota(quota_reset(text)))
    } else if ["error:", "error ", "fatal:", "fatal "]
        .iter()
        .any(|prefix| lowered.trim_start().starts_with(prefix))
    {
        Some(Blockage::Failure)
    } else {
        None
    }
}

fn quota_reset(text: &str) -> Option<OffsetDateTime> {
    let lowered = text.to_ascii_lowercase();
    if let Some(position) = lowered.find("resets in ") {
        let mut remaining = &lowered[position + "resets in ".len()..];
        let mut seconds = 0i64;
        for (unit, multiplier) in [('d', 86_400), ('h', 3_600), ('m', 60), ('s', 1)] {
            let digits = remaining.trim_start();
            let Some(end) = digits.find(|character: char| !character.is_ascii_digit()) else {
                break;
            };
            if end == 0 {
                break;
            }
            if let Some(rest) = digits[end..].strip_prefix(unit) {
                let count: i64 = digits[..end].parse().ok()?;
                seconds = seconds.checked_add(count.checked_mul(multiplier)?)?;
                remaining = rest;
                if remaining.is_empty() || remaining.starts_with(['.', ',', ';', ')']) {
                    break;
                }
            }
        }
        let trailing = remaining.trim_start();
        if seconds > 0 && (trailing.is_empty() || remaining.starts_with(['.', ',', ';', ')', ' ']))
        {
            return OffsetDateTime::now_utc().checked_add(time::Duration::seconds(seconds));
        }
    }
    if let Some(position) = lowered.find("resets at ") {
        let candidate = text[position + "resets at ".len()..]
            .split_whitespace()
            .next()?
            .trim_end_matches(['.', ',', ';', ')']);
        if let Ok(timestamp) = OffsetDateTime::parse(candidate, &Rfc3339) {
            return Some(timestamp);
        }
    }
    None
}

async fn line(
    reader: &mut (impl AsyncBufRead + Unpin),
    buffer: &mut Vec<u8>,
) -> Result<bool, Outcome> {
    const MAX_LINE: u64 = 10 * 1024 * 1024;
    buffer.clear();
    let size = reader
        .take(MAX_LINE + 1)
        .read_until(b'\n', buffer)
        .await
        .map_err(|_| Outcome::Transient("grok_read_failed"))?;
    if size as u64 > MAX_LINE {
        return Err(Outcome::Permanent("grok_invalid_frame"));
    }
    Ok(size != 0)
}

async fn read_diagnostics(
    mut stderr: impl AsyncBufRead + Unpin,
    secrets: &SecretRedactor,
) -> Result<Option<Diagnostic<Blockage>>, Outcome> {
    let mut buffer = Vec::new();
    let mut blocked = None;
    while line(&mut stderr, &mut buffer).await? {
        let text = String::from_utf8_lossy(&buffer);
        if let Some(kind) = blockage(&text) {
            Diagnostic::keep(&mut blocked, kind, Some(&text), secrets);
        }
    }
    Ok(blocked)
}

async fn read_stream(
    mut stdout: impl AsyncBufRead + Unpin,
    key: u64,
    cwd: &Path,
    secrets: &SecretRedactor,
    events: &mpsc::UnboundedSender<SessionEvent>,
) -> Result<(), Outcome> {
    let mut buffer = Vec::new();
    let mut started = false;
    let mut terminal = None;
    let mut blocked = None;
    let mut cumulative_usage = TokenUsage::default();
    let mut turn = TurnActivity::default();
    while line(&mut stdout, &mut buffer).await? {
        if buffer.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let mut message: Value =
            serde_json::from_slice(&buffer).map_err(|_| Outcome::Permanent("grok_invalid_json"))?;
        if !started
            && let Some(session_id) = message["session_id"]
                .as_str()
                .or_else(|| message["sessionId"].as_str())
                .filter(|id| !id.is_empty())
        {
            started = true;
            let _ = events.send(SessionEvent::Started {
                key,
                session_id: session_id.into(),
            });
        }
        match message["type"].as_str() {
            Some("system") => {
                if message["subtype"].as_str() != Some("init") {
                    let _ = events.send(SessionEvent::activity(key));
                }
            }
            Some("tool_call") => {
                let completed = message["subtype"].as_str() == Some("completed");
                if completed {
                    for detail in tool_call_errors(&message["tool_call"]) {
                        if let Some(kind @ (Blockage::Permission | Blockage::Authentication)) =
                            blockage(detail)
                        {
                            Diagnostic::keep(&mut blocked, kind, Some(detail), secrets);
                        }
                    }
                }
                if let Some(tool_call) = message.get_mut("tool_call") {
                    secrets.redact_fields(tool_call);
                }
                let step = extract_tool_call_activity(&message["tool_call"], completed, cwd);
                let _ = events.send(SessionEvent::Activity {
                    key,
                    step,
                    turn_summary: None,
                });
            }
            Some("result") if terminal.is_none() => {
                for detail in result_errors(&message) {
                    if let Some(kind) = blockage(detail) {
                        Diagnostic::keep(&mut blocked, kind, Some(detail), secrets);
                    }
                }
                let is_error = message["is_error"].as_bool().unwrap_or(false);
                let has_errors = result_errors(&message).next().is_some();
                let ok = message["subtype"].as_str() == Some("success") && !is_error && !has_errors;
                terminal = Some(if ok {
                    Ok(())
                } else {
                    let detail = result_errors(&message)
                        .next()
                        .or_else(|| message["result"].as_str());
                    Err(Outcome::Transient("grok_result_failed")
                        .with_detail(detail.and_then(|text| secrets.excerpt(text))))
                });
                secrets.redact_fields(&mut message);
                let (step, turn_summary) = turn.finish(&message, ok);
                let _ = events.send(SessionEvent::Activity {
                    key,
                    step,
                    turn_summary,
                });
                if let Some(usage) = token_usage(&message["usage"]) {
                    let _ = events.send(SessionEvent::Metrics {
                        key,
                        usage,
                        rate_limits: None,
                    });
                }
            }
            Some("error") if terminal.is_none() => {
                let detail = message["message"]
                    .as_str()
                    .or_else(|| message["error"]["message"].as_str())
                    .or_else(|| message["error"].as_str());
                if let Some(kind) = detail.and_then(blockage) {
                    Diagnostic::keep(&mut blocked, kind, detail, secrets);
                }
                let detail = detail.and_then(|text| secrets.excerpt(text));
                let step = detail.as_ref().and_then(|detail| {
                    ActivityStep::new(
                        ActivityKind::Lifecycle,
                        detail.as_str(),
                        Some(ActivityStatus::Failed),
                    )
                });
                terminal = Some(Err(
                    Outcome::Transient("grok_result_failed").with_detail(detail)
                ));
                let _ = events.send(SessionEvent::Activity {
                    key,
                    step,
                    turn_summary: None,
                });
                if let Some(usage) = token_usage(&message["usage"]) {
                    let _ = events.send(SessionEvent::Metrics {
                        key,
                        usage,
                        rate_limits: None,
                    });
                }
            }
            Some("result") | None => return Err(Outcome::Permanent("grok_invalid_frame")),
            Some(kind) => {
                let kind = kind.to_owned();
                secrets.redact_fields(&mut message);
                let step = turn.observe(&kind, &message);
                let _ = events.send(SessionEvent::Activity {
                    key,
                    step,
                    turn_summary: None,
                });
                let usage = token_usage(&message["usage"])
                    .or_else(|| token_usage(&message["message"]["usage"]));
                if let Some(step) = usage {
                    add_usage(&mut cumulative_usage, &step);
                    let _ = events.send(SessionEvent::Metrics {
                        key,
                        usage: cumulative_usage.clone(),
                        rate_limits: None,
                    });
                }
            }
        }
    }
    if let Some(blocked) = blocked {
        return Err(blocked.outcome(Blockage::outcome));
    }
    terminal.ok_or(Outcome::Transient("grok_missing_result"))??;
    Ok(())
}

fn extract_tool_call_activity(
    tool_call: &Value,
    completed: bool,
    cwd: &Path,
) -> Option<ActivityStep> {
    let failed = completed
        && (tool_call_errors(tool_call).next().is_some()
            || !tool_call["shellToolCall"]["result"]["failure"].is_null()
            || !tool_call["editToolCall"]["result"]["error"].is_null()
            || !tool_call["writeToolCall"]["result"]["error"].is_null());
    let status = if !completed {
        ActivityStatus::Running
    } else if failed {
        ActivityStatus::Failed
    } else {
        ActivityStatus::Completed
    };

    if let Some(cmd) = tool_call["shellToolCall"]["args"]["command"].as_str() {
        if let Some(pub_tool) = extract_agent_tool_name(cmd) {
            return ActivityStep::new(ActivityKind::Tool, pub_tool, Some(status));
        }
        return ActivityStep::new(ActivityKind::Command, cmd, Some(status));
    }
    for key in [
        "readToolCall",
        "editToolCall",
        "writeToolCall",
        "patchToolCall",
        "deleteToolCall",
    ] {
        let args = &tool_call[key]["args"];
        if let Some(raw_path) = args["path"]
            .as_str()
            .or_else(|| args["filePath"].as_str())
            .or_else(|| args["file_path"].as_str())
            && let Some(rel) = relative_path_summary(raw_path, Some(cwd))
        {
            return ActivityStep::new(ActivityKind::File, &rel, Some(status));
        }
    }
    if let Some(name) = tool_call["function"]["name"]
        .as_str()
        .or_else(|| tool_call["name"].as_str())
    {
        return ActivityStep::new(ActivityKind::Tool, name, Some(status));
    }
    None
}

const MAX_THINKING_CHARS: usize = 8_192;

#[derive(Default)]
struct TurnActivity {
    thinking: String,
    visible_thinking: Option<String>,
    last_assistant: Option<String>,
}

impl TurnActivity {
    fn observe(&mut self, kind: &str, message: &Value) -> Option<ActivityStep> {
        match kind {
            "thinking" => {
                let text = message["text"].as_str().unwrap_or("");
                if message["subtype"].as_str() == Some("completed") {
                    self.finish_thinking(text)
                } else {
                    self.push_thinking(text)
                }
            }
            "assistant" => self.push_assistant(message),
            _ => None,
        }
    }

    fn push_thinking(&mut self, text: &str) -> Option<ActivityStep> {
        if text.is_empty() {
            return None;
        }
        Self::push_chars(&mut self.thinking, text);
        let step = ActivityStep::new(
            ActivityKind::Thinking,
            &self.thinking,
            Some(ActivityStatus::Running),
        )?;
        if self.visible_thinking.as_ref() == Some(&step.summary) {
            return None;
        }
        self.visible_thinking = Some(step.summary.clone());
        Some(step)
    }

    fn finish_thinking(&mut self, text: &str) -> Option<ActivityStep> {
        if !text.is_empty() && (self.thinking.is_empty() || text.starts_with(&self.thinking)) {
            self.thinking.clear();
            Self::push_chars(&mut self.thinking, text);
        }
        let step = ActivityStep::new(
            ActivityKind::Thinking,
            &self.thinking,
            Some(ActivityStatus::Completed),
        );
        self.thinking.clear();
        self.visible_thinking = None;
        step
    }

    fn push_assistant(&mut self, message: &Value) -> Option<ActivityStep> {
        let text = message["message"]["content"]
            .as_array()
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|block| block["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .or_else(|| message["text"].as_str().map(str::to_owned))?;
        let step = ActivityStep::new(
            ActivityKind::Message,
            &text,
            Some(ActivityStatus::Completed),
        )?;
        self.last_assistant = Some(text);
        Some(step)
    }

    fn finish(&self, message: &Value, ok: bool) -> (Option<ActivityStep>, Option<String>) {
        if let Some(assistant) = &self.last_assistant {
            let summary = sanitize_turn_summary(assistant);
            if !ok && let Some(err) = result_errors(message).next() {
                return (
                    ActivityStep::new(ActivityKind::Lifecycle, err, Some(ActivityStatus::Failed)),
                    summary,
                );
            }
            return (None, summary);
        }
        extract_result_activity(message, ok)
    }

    fn push_chars(buffer: &mut String, extra: &str) {
        let remaining = MAX_THINKING_CHARS.saturating_sub(buffer.chars().count());
        if remaining == 0 || extra.is_empty() {
            return;
        }
        buffer.extend(extra.chars().take(remaining));
    }
}

fn extract_result_activity(message: &Value, ok: bool) -> (Option<ActivityStep>, Option<String>) {
    let status = if ok {
        ActivityStatus::Completed
    } else {
        ActivityStatus::Failed
    };
    if let Some(text) = message["result"].as_str().filter(|s| !s.trim().is_empty()) {
        let step = ActivityStep::new(ActivityKind::Message, text, Some(status));
        let summary = sanitize_turn_summary(text);
        return (step, summary);
    }
    if !ok && let Some(err) = result_errors(message).next() {
        return (
            ActivityStep::new(ActivityKind::Lifecycle, err, Some(ActivityStatus::Failed)),
            None,
        );
    }
    (None, None)
}

fn tool_call_errors(tool_call: &Value) -> impl Iterator<Item = &str> {
    [
        tool_call["shellToolCall"]["result"]["spawnError"]["error"].as_str(),
        tool_call["readToolCall"]["result"]["error"]["errorMessage"].as_str(),
        tool_call["readToolCall"]["result"]["error"].as_str(),
        tool_call["function"]["result"]["error"].as_str(),
        tool_call["function"]["result"]["error"]["message"].as_str(),
    ]
    .into_iter()
    .flatten()
    .filter(|text| !text.is_empty())
}

fn result_errors(message: &Value) -> impl Iterator<Item = &str> {
    fn error_text(error: &Value) -> Option<&str> {
        error.as_str().or_else(|| error["message"].as_str())
    }

    let single = error_text(&message["error"]).into_iter();
    let list = message["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(error_text);
    single.chain(list).filter(|text| !text.trim().is_empty())
}

fn add_usage(total: &mut TokenUsage, step: &TokenUsage) {
    fn add(target: &mut Option<u64>, delta: Option<u64>) {
        if let Some(delta) = delta {
            *target = Some(target.unwrap_or_default().saturating_add(delta));
        }
    }

    add(&mut total.input_tokens, step.input_tokens);
    add(&mut total.output_tokens, step.output_tokens);
    add(&mut total.total_tokens, step.total_tokens);
}

fn token_usage(usage: &Value) -> Option<TokenUsage> {
    if !usage.is_object() {
        return None;
    }
    let count = |fields: &[&str]| fields.iter().find_map(|field| usage[*field].as_u64());
    let uncached_input = count(&["inputTokens", "input_tokens", "prompt_tokens"]);
    let cache_read = count(&["cacheReadTokens", "cache_read_input_tokens"]);
    let cache_write = count(&["cacheWriteTokens", "cache_creation_input_tokens"]);
    let input_tokens = [uncached_input, cache_read, cache_write]
        .into_iter()
        .flatten()
        .reduce(u64::saturating_add);
    let output_tokens = count(&["outputTokens", "output_tokens", "completion_tokens"]);
    let total_tokens = count(&["totalTokens", "total_tokens"]).or_else(|| {
        input_tokens
            .zip(output_tokens)
            .map(|(input, output)| input.saturating_add(output))
    });
    let usage = TokenUsage {
        input_tokens,
        output_tokens,
        total_tokens,
    };
    (!usage.is_empty()).then_some(usage)
}
