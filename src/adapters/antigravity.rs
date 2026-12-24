use crate::{
    adapters::{
        github::publish::{PublicationSession, Publisher},
        publication, resolve_executable, terminate,
    },
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, Diagnostic, MAX_ACTIVITY_SUMMARY_CHARS,
        Outcome, Run, SecretRedactor, SessionEvent, TokenUsage, extract_agent_tool_name,
        relative_path_summary, sanitize_summary, sanitize_turn_summary,
    },
    workflow::{AgentKind, AntigravitySettings},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    env,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use time::OffsetDateTime;
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

pub use publication::request_publication;

#[derive(Clone)]
pub struct Antigravity {
    executable: PathBuf,
    tracker_secret: Arc<str>,
    removed_env: Vec<String>,
    turn_timeout: Duration,
    mode: Option<String>,
    model: Option<String>,
    publisher: Option<Arc<Publisher>>,
}

impl Antigravity {
    pub fn new(settings: &AntigravitySettings, tracker_secret: &str) -> Result<Self, String> {
        let path = &settings.executable;
        Ok(Self {
            executable: resolve_executable(path).ok_or_else(|| {
                format!(
                    "Antigravity executable is unavailable (antigravity.executable): {}",
                    path.display()
                )
            })?,
            tracker_secret: tracker_secret.into(),
            removed_env: Vec::new(),
            turn_timeout: Duration::from_millis(settings.turn_timeout_ms),
            mode: settings.mode.clone(),
            model: settings.model.clone(),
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
        command
            .args([
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
            ])
            .current_dir(cwd)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        if let Some(mode) = &self.mode {
            command.args(["--mode", mode]);
        }
        if let Some(model) = &self.model {
            command.args(["--model", model]);
        }
        for name in [
            "PATH",
            "HOME",
            "USER",
            "LOGNAME",
            "LANG",
            "LC_ALL",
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
                && let Some(value) = env::var_os(name)
            {
                command.env(name, value);
            }
        }
        command
    }
}

impl Agent for Antigravity {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        kind == AgentKind::Antigravity && self.publisher.is_some()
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
                match publication::Channel::open("Antigravity", publisher.review_enabled()) {
                    Ok((channel, instructions)) => {
                        run.prompt.push_str("\n\n");
                        run.prompt.push_str(&instructions);
                        Some((channel, publisher))
                    }
                    Err(error) => {
                        tracing::warn!(event = "publication_channel_failed", issue_id = %run.ticket.id,
                            issue_identifier = %run.ticket.identifier, %error);
                        return Outcome::Permanent("antigravity_publication_channel_unavailable");
                    }
                }
            } else {
                None
            };
            let Ok(mut child) = agent.command(&run.cwd).spawn() else {
                return Outcome::Permanent("antigravity_executable_unavailable");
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
                            Err(Outcome::Transient("antigravity_publication_channel_unavailable"))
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
                    result.unwrap_or(Err(Outcome::Transient("antigravity_turn_timeout")))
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
                    Outcome::Transient("antigravity_publication_pending")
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
    let mut input = child.stdin.take().expect("piped stdin");
    let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
    let stderr = BufReader::new(child.stderr.take().expect("piped stderr"));
    let (written, stream, diagnostics) = tokio::join!(
        async move {
            let mut message = json!({"event": "user", "message": {"content": run.prompt}})
                .to_string()
                .into_bytes();
            message.push(b'\n');
            input.write_all(&message).await
        },
        read_stream(stdout, run.key, &run.cwd, &run.secrets, events),
        read_diagnostics(stderr, &run.secrets),
    );
    let status = child
        .wait()
        .await
        .map_err(|_| Outcome::Transient("antigravity_wait_failed"))?;
    let diagnostics = diagnostics?;
    let diagnostic_kind = diagnostics.as_ref().map(|diagnostic| diagnostic.kind);
    let stream_kind = stream.as_ref().err().map(Outcome::classification);
    // An explicit quota outranks a headless refusal. Authentication still wins.
    let prefer_diagnostics = match (diagnostic_kind, stream_kind) {
        (Some(Blockage::Authentication), _) => true,
        (Some(Blockage::Permission), Some(Outcome::QuotaExhausted(_))) => false,
        (Some(Blockage::Permission), _) => true,
        (Some(Blockage::Quota(reset)), Some(Outcome::QuotaExhausted(stream_reset))) => {
            reset > *stream_reset
        }
        (
            Some(Blockage::Quota(_)),
            Some(Outcome::Permanent("antigravity_authentication_required")),
        ) => false,
        (Some(Blockage::Quota(_)), _) => true,
        (Some(_), None) => true,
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
    written.map_err(|_| Outcome::Transient("antigravity_input_closed"))?;
    if !status.success() {
        return Err(Outcome::Transient("antigravity_exit_failed"));
    }
    Ok(())
}

// Authentication outranks an explicit quota, which outranks a headless refusal.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Blockage {
    Failure,
    Permission,
    Quota(Option<OffsetDateTime>),
    Authentication,
}

impl Blockage {
    fn outcome(self) -> Outcome {
        match self {
            Self::Authentication => Outcome::Permanent("antigravity_authentication_required"),
            Self::Permission => Outcome::Permanent("antigravity_permission_denied"),
            Self::Quota(reset) => Outcome::QuotaExhausted(reset),
            Self::Failure => Outcome::Transient("antigravity_diagnostic_error"),
        }
    }
}

fn blockage(text: &str, include_quota: bool) -> Option<Blockage> {
    let text = text.to_ascii_lowercase();
    if [
        "authentication required",
        "not authenticated",
        "login required",
        "not logged in",
        "please log in",
        "unauthenticated",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
    {
        Some(Blockage::Authentication)
    } else if include_quota
        && [
            "individual quota reached",
            "quota exhausted",
            "quota has been exhausted",
            "quota_exhausted",
        ]
        .iter()
        .any(|phrase| text.contains(phrase))
    {
        Some(Blockage::Quota(quota_reset(&text)))
    } else if [
        "permission check failed for unsandboxed",
        "permission denied",
        "permission_denied",
        "permission required",
        "requires approval",
        "requires user approval",
        "requires confirmation",
        "approval required",
        "approval denied",
        "denied by policy",
        "blocked by policy",
        "permissions.allow",
        "not allowed in headless",
        "soft-denied",
        "soft-denying",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
        || ((text.contains("headless") || text.contains("non-interactive"))
            && (text.contains("denied") || text.contains("approval")))
    {
        Some(Blockage::Permission)
    } else if ["error:", "error ", "fatal:", "fatal "]
        .iter()
        .any(|prefix| text.trim_start().starts_with(prefix))
    {
        Some(Blockage::Failure)
    } else {
        None
    }
}

fn field_blockage(fields: [&Value; 3], include_quota: bool) -> Option<Blockage> {
    fields
        .into_iter()
        .filter_map(Value::as_str)
        .filter_map(|text| blockage(text, include_quota))
        .max()
}

fn quota_reset(text: &str) -> Option<OffsetDateTime> {
    let (_, remaining) = text.trim().split_once("resets in ")?;
    let mut remaining = remaining;
    let mut seconds = 0i64;
    for (unit, multiplier) in [('d', 86_400), ('h', 3_600), ('m', 60), ('s', 1)] {
        let digits = remaining.trim_start();
        let end = digits.find(|character: char| !character.is_ascii_digit())?;
        if let Some(rest) = digits[end..].strip_prefix(unit) {
            let count: i64 = digits[..end].parse().ok()?;
            seconds = seconds.checked_add(count.checked_mul(multiplier)?)?;
            remaining = rest;
            if remaining.is_empty() || remaining.starts_with('.') {
                break;
            }
        }
    }
    if seconds > 0 && (remaining.is_empty() || remaining.starts_with('.')) {
        OffsetDateTime::now_utc().checked_add(time::Duration::seconds(seconds))
    } else {
        None
    }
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
        .map_err(|_| Outcome::Transient("antigravity_read_failed"))?;
    if size as u64 > MAX_LINE {
        return Err(Outcome::Permanent("antigravity_invalid_frame"));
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
        let line = String::from_utf8_lossy(&buffer);
        let diagnostic = line
            .trim()
            .strip_prefix("AGY_ERROR:")
            .and_then(|json| serde_json::from_str::<Value>(json).ok());
        if let Some(diagnostic) = diagnostic {
            let detail = diagnostic_text(&[
                &diagnostic["short_error"],
                &diagnostic["message"],
                &diagnostic["status"],
            ]);
            let kind = field_blockage(
                [
                    &diagnostic["status"],
                    &diagnostic["short_error"],
                    &diagnostic["message"],
                ],
                true,
            )
            .unwrap_or(Blockage::Failure);
            Diagnostic::keep(&mut blocked, kind, detail, secrets);
        } else if let Some(kind) = blockage(&line, true) {
            Diagnostic::keep(&mut blocked, kind, Some(&line), secrets);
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
    let mut terminal = None;
    let mut blocked = None;
    let mut tool_failed = false;
    let mut tool_detail = None;
    let mut usage = StreamUsage::default();
    let mut responses = StreamResponses::default();
    while line(&mut stdout, &mut buffer).await? {
        let mut message: Value = serde_json::from_slice(&buffer)
            .map_err(|_| Outcome::Permanent("antigravity_invalid_json"))?;
        match message["event"].as_str() {
            Some("init")
                if let Some(session_id) = message["conversation_id"].as_str()
                    && !session_id.is_empty() =>
            {
                let _ = events.send(SessionEvent::Started {
                    key,
                    session_id: session_id.into(),
                });
            }
            Some("step_update") => {
                let tool = &message["step_update"]["tool_info"];
                let error = &tool["error"];
                if !error.is_null() {
                    tool_failed = true;
                    let detail = diagnostic_text(&[
                        &error["message"],
                        error,
                        &tool["command"],
                        &tool["args"]["CommandLine"],
                        &tool["args"]["command"],
                        &tool["parameters"]["CommandLine"],
                        &tool["parameters"]["command"],
                        &tool["name"],
                        &error["type"],
                    ]);
                    let fields = [&error["type"], &error["message"], error];
                    let kind = field_blockage(fields, false);
                    // A tool error can quote a quota message. Only a permission denial
                    // makes that quota relevant to the turn.
                    let kind = if kind == Some(Blockage::Permission) {
                        field_blockage(fields, true)
                    } else {
                        kind
                    };
                    if let Some(kind) = kind {
                        Diagnostic::keep(&mut blocked, kind, detail, secrets);
                    }
                    tool_detail = detail
                        .and_then(|text| secrets.excerpt(text))
                        .or(tool_detail);
                }
                let step = &mut message["step_update"];
                if step["step_type"] != "agent_response" {
                    secrets.redact_fields(step);
                }
                let (activity, turn_summary) = match step["step_type"].as_str() {
                    Some("agent_response") => responses.update(step, secrets),
                    Some("user_input" | "checkpoint") => (None, None),
                    _ => (extract_step_activity(step, cwd), None),
                };
                let _ = events.send(SessionEvent::Activity {
                    key,
                    step: activity,
                    turn_summary,
                });
                if let Some(tokens) = token_usage(&step["usage"]) {
                    usage.step(step["step_index"].as_u64(), &tokens);
                    let _ = events.send(SessionEvent::Metrics {
                        key,
                        usage: usage.total.clone(),
                        rate_limits: None,
                    });
                }
            }
            Some("result") if terminal.is_none() => {
                let result = &mut message["result"];
                let error = &result["error"];
                let fields = [&error["message"], error, &error["type"]];
                let detail = diagnostic_text(&fields);
                if let Some(kind) = field_blockage(fields, true) {
                    Diagnostic::keep(&mut blocked, kind, detail, secrets);
                }
                let ok = result["status"].as_str() == Some("SUCCESS")
                    && (error.is_null() || error.as_str() == Some(""));
                terminal = Some(if ok {
                    Ok(())
                } else {
                    let outcome = if result["status"] == "WAITING" {
                        Outcome::Permanent("antigravity_waiting_for_input")
                    } else {
                        Outcome::Transient("antigravity_result_failed")
                    };
                    Err(outcome.with_detail(detail.and_then(|text| secrets.excerpt(text))))
                });
                secrets.redact_fields(result);
                let (mut activity, turn_summary) = extract_result_activity(result, ok);
                if let Some(summary) = turn_summary.as_deref()
                    && activity
                        .as_ref()
                        .is_some_and(|step| step.kind == ActivityKind::Message)
                    && responses.repeats(summary)
                {
                    activity = None;
                }
                let _ = events.send(SessionEvent::Activity {
                    key,
                    step: activity,
                    turn_summary,
                });
                if let Some(usage) = token_usage(&result["usage"]) {
                    // The result already includes usage reported by individual steps.
                    let _ = events.send(SessionEvent::Metrics {
                        key,
                        usage,
                        rate_limits: None,
                    });
                }
            }
            Some("result") | None => return Err(Outcome::Permanent("antigravity_invalid_frame")),
            _ => {}
        }
    }
    if let Some(blocked) = blocked {
        return Err(blocked.outcome(Blockage::outcome));
    }
    let terminal = terminal.unwrap_or(Err(Outcome::Transient("antigravity_missing_result")));
    if let Err(outcome) = terminal {
        return Err(outcome.with_detail(tool_detail));
    }
    if tool_failed {
        return Err(Outcome::Transient("antigravity_tool_failed").with_detail(tool_detail));
    }
    Ok(())
}

#[derive(Default)]
struct StreamResponses {
    pending: VecDeque<(u64, ResponseText)>,
    last_message: Option<String>,
}

impl StreamResponses {
    fn update(
        &mut self,
        step: &Value,
        secrets: &SecretRedactor,
    ) -> (Option<ActivityStep>, Option<String>) {
        const MAX_PENDING_RESPONSES: usize = 50;

        let index = step["step_index"].as_u64();
        let delta = step["text_delta"].as_str().unwrap_or_default();
        let position = index.and_then(|index| {
            self.pending
                .iter()
                .position(|(pending_index, _)| *pending_index == index)
        });
        match step["state"].as_str() {
            Some("ACTIVE")
                if let Some(index) = index
                    && !delta.is_empty() =>
            {
                let position = position.unwrap_or_else(|| {
                    if self.pending.len() == MAX_PENDING_RESPONSES {
                        self.pending.pop_front();
                    }
                    self.pending.push_back((index, ResponseText::default()));
                    self.pending.len() - 1
                });
                let response = &mut self.pending[position].1;
                if response.truncated {
                    return (None, None);
                }
                response.append(delta);
                let preview = if response.truncated || delta.contains(char::is_whitespace) {
                    response.preview(secrets)
                } else {
                    None
                };
                (None, preview)
            }
            Some("DONE") => {
                let mut response = position
                    .and_then(|position| self.pending.remove(position))
                    .map(|(_, response)| response)
                    .unwrap_or_default();
                response.append(delta);
                let text = secrets.redact(&response.text).into_owned();
                if !text.trim().is_empty() {
                    self.last_message = Some(text.clone());
                }
                let step = ActivityStep::new(
                    ActivityKind::Message,
                    &text,
                    Some(ActivityStatus::Completed),
                );
                (step, sanitize_turn_summary(&text))
            }
            _ => (None, None),
        }
    }

    fn repeats(&self, summary: &str) -> bool {
        self.last_message
            .as_deref()
            .and_then(sanitize_turn_summary)
            .as_deref()
            == Some(summary)
    }
}

#[derive(Default)]
struct ResponseText {
    text: String,
    last_preview: Option<String>,
    truncated: bool,
}

impl ResponseText {
    fn append(&mut self, delta: &str) {
        const MAX_RESPONSE_BYTES: usize = 16 * 1024;
        if self.truncated {
            return;
        }
        let remaining = MAX_RESPONSE_BYTES - self.text.len();
        if delta.len() <= remaining {
            self.text.push_str(delta);
        } else {
            let end = delta.floor_char_boundary(remaining);
            self.text.push_str(&delta[..end]);
            self.truncated = true;
            if !delta[end..].starts_with(char::is_whitespace) {
                let end = self.text.rfind(char::is_whitespace).unwrap_or_default();
                self.text.truncate(end);
            }
        }
    }

    fn preview(&mut self, secrets: &SecretRedactor) -> Option<String> {
        // Wait for a word boundary so a secret split across deltas is redacted as a whole.
        let text = if self.truncated {
            &self.text
        } else {
            self.text.rsplit_once(char::is_whitespace)?.0
        };
        let summary = sanitize_turn_summary(&secrets.redact(text))?;
        if self.last_preview.as_ref() == Some(&summary) {
            return None;
        }
        self.last_preview = Some(summary.clone());
        Some(summary)
    }
}

fn step_status(step: &Value) -> Option<ActivityStatus> {
    if !step["tool_info"]["error"].is_null() {
        return Some(ActivityStatus::Failed);
    }
    match step["state"]
        .as_str()
        .or_else(|| step["status"].as_str())
        .map(str::to_ascii_uppercase)
        .as_deref()
    {
        Some("ACTIVE" | "RUNNING" | "IN_PROGRESS" | "PENDING" | "STARTED") => {
            Some(ActivityStatus::Running)
        }
        Some("DONE" | "COMPLETED" | "SUCCESS" | "FINISHED") => Some(ActivityStatus::Completed),
        Some("ERROR" | "FAILED" | "CANCELLED") => Some(ActivityStatus::Failed),
        _ => None,
    }
}

fn extract_step_activity(step: &Value, cwd: &Path) -> Option<ActivityStep> {
    let status = step_status(step);
    if let Some(subagents) = step["subagent_info"]["subagents"].as_array() {
        let mut summary = String::from("Délégation");
        let mut separator = " : ";
        for subagent in subagents {
            let label = [&subagent["type_name"], &subagent["role"]]
                .into_iter()
                .filter_map(Value::as_str)
                .filter(|value| !value.contains(['/', '\\', ':']))
                .find_map(|value| sanitize_summary(value, MAX_ACTIVITY_SUMMARY_CHARS));
            if let Some(label) = label {
                summary.push_str(separator);
                summary.push_str(&label);
                separator = ", ";
                if summary.len() >= MAX_ACTIVITY_SUMMARY_CHARS {
                    break;
                }
            }
        }
        return ActivityStep::new(ActivityKind::Tool, &summary, status);
    }

    let tool_info = &step["tool_info"];
    let name = first_str(&[
        &tool_info["name"],
        &tool_info["tool_name"],
        &tool_info["tool"],
        &step["tool_name"],
    ])
    .unwrap_or_default();
    if tool_info.is_object() || !name.is_empty() {
        let lower_name = name.to_ascii_lowercase();
        let command = first_str(&[
            &tool_info["command"],
            &tool_info["args"]["command"],
            &tool_info["args"]["CommandLine"],
            &tool_info["args"]["cmd"],
            &tool_info["input"]["command"],
            &tool_info["input"]["CommandLine"],
            &tool_info["parameters"]["command"],
            &tool_info["parameters"]["CommandLine"],
            &tool_info["parameters"]["cmd"],
        ]);
        let path = first_str(&[
            &tool_info["path"],
            &tool_info["file_path"],
            &tool_info["target_file"],
            &tool_info["args"]["path"],
            &tool_info["args"]["Path"],
            &tool_info["args"]["file_path"],
            &tool_info["args"]["TargetFile"],
            &tool_info["args"]["AbsolutePath"],
            &tool_info["input"]["path"],
            &tool_info["input"]["Path"],
            &tool_info["input"]["file_path"],
            &tool_info["parameters"]["path"],
            &tool_info["parameters"]["Path"],
            &tool_info["parameters"]["file_path"],
            &tool_info["parameters"]["TargetFile"],
            &tool_info["parameters"]["AbsolutePath"],
        ]);
        let error_label = tool_info["error"]["type"]
            .as_str()
            .or_else(|| tool_info["error"]["message"].as_str())
            .or_else(|| tool_info["error"].as_str());

        if let Some(cmd) = command {
            if let Some(pub_tool) = extract_agent_tool_name(cmd) {
                return ActivityStep::new(ActivityKind::Tool, pub_tool, status);
            }
            return ActivityStep::new(ActivityKind::Command, cmd, status);
        }
        if let Some(raw_path) = path
            && let Some(rel) = relative_path_summary(raw_path, Some(cwd))
        {
            return ActivityStep::new(ActivityKind::File, &rel, status);
        }
        if is_command_tool(&lower_name) {
            let label = first_str(&[&tool_info["summary"], &tool_info["title"]]).unwrap_or(name);
            return ActivityStep::new(ActivityKind::Command, label, status);
        }
        if is_file_tool(&lower_name) {
            let label = first_str(&[&tool_info["summary"], &tool_info["title"]]).unwrap_or(name);
            return ActivityStep::new(ActivityKind::File, label, status);
        }
        if !name.is_empty() {
            let label = match error_label {
                Some(err) if !err.trim().is_empty() => format!("{name} — {err}"),
                _ => name.to_owned(),
            };
            return ActivityStep::new(ActivityKind::Tool, &label, status);
        }
        if let Some(err) = error_label {
            return ActivityStep::new(ActivityKind::Tool, err, Some(ActivityStatus::Failed));
        }
    }

    let step_type = step["step_type"]
        .as_str()
        .unwrap_or("")
        .to_ascii_lowercase();
    match step_type.as_str() {
        "thinking" | "thought" | "reasoning" => {
            let text = first_str(&[&step["summary"], &step["text"], &step["thought"]])
                .unwrap_or("Réflexion");
            ActivityStep::new(ActivityKind::Thinking, text, status)
        }
        "message" | "assistant" | "response" | "text" => {
            let text = first_str(&[&step["text"], &step["message"], &step["summary"]])?;
            ActivityStep::new(ActivityKind::Message, text, status)
        }
        "command" => {
            let cmd = first_str(&[&step["command"], &step["summary"]])?;
            if let Some(pub_tool) = extract_agent_tool_name(cmd) {
                return ActivityStep::new(ActivityKind::Tool, pub_tool, status);
            }
            ActivityStep::new(ActivityKind::Command, cmd, status)
        }
        "file" => {
            let raw_path = first_str(&[&step["path"], &step["file"], &step["summary"]])?;
            let rel = relative_path_summary(raw_path, Some(cwd))?;
            ActivityStep::new(ActivityKind::File, &rel, status)
        }
        _ => {
            let text = first_str(&[&step["summary"], &step["title"]])?;
            ActivityStep::new(ActivityKind::Tool, text, status)
        }
    }
}

fn extract_result_activity(result: &Value, ok: bool) -> (Option<ActivityStep>, Option<String>) {
    let text = first_str(&[
        &result["response"],
        &result["summary"],
        &result["text"],
        &result["message"],
        &result["output"],
        &result["content"],
    ]);
    let status = if ok {
        ActivityStatus::Completed
    } else {
        ActivityStatus::Failed
    };
    if let Some(text) = text {
        let step = ActivityStep::new(ActivityKind::Message, text, Some(status));
        let summary = sanitize_turn_summary(text);
        return (step, summary);
    }
    if !ok
        && let Some(err) = result["error"].as_str()
        && !err.trim().is_empty()
    {
        return (
            ActivityStep::new(ActivityKind::Lifecycle, err, Some(ActivityStatus::Failed)),
            None,
        );
    }
    (None, None)
}

fn diagnostic_text<'a>(values: &[&'a Value]) -> Option<&'a str> {
    values
        .iter()
        .find_map(|value| value.as_str().filter(|text| !text.trim().is_empty()))
}

fn first_str<'a>(values: &[&'a Value]) -> Option<&'a str> {
    values
        .iter()
        .find_map(|value| value.as_str().map(str::trim).filter(|s| !s.is_empty()))
}

fn is_command_tool(name: &str) -> bool {
    matches!(
        name,
        "run_command" | "shell" | "bash" | "exec" | "terminal" | "execute_command" | "command"
    )
}

fn is_file_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "view_file"
            | "write_file"
            | "write_to_file"
            | "edit_file"
            | "replace_file_content"
            | "multi_replace_file_content"
            | "create_file"
            | "delete_file"
            | "grep_search"
            | "find_by_name"
            | "list_dir"
    )
}

fn token_usage(usage: &Value) -> Option<TokenUsage> {
    let usage = TokenUsage {
        input_tokens: usage["input_tokens"].as_u64(),
        output_tokens: usage["output_tokens"].as_u64(),
        total_tokens: usage["total_tokens"].as_u64(),
    };
    (!usage.is_empty()).then_some(usage)
}

#[derive(Default)]
struct StreamUsage {
    by_step: HashMap<u64, TokenUsage>,
    indexed_total: TokenUsage,
    total: TokenUsage,
}

impl StreamUsage {
    fn step(&mut self, index: Option<u64>, usage: &TokenUsage) {
        fn add(total: &mut Option<u64>, delta: Option<u64>) {
            if let Some(delta) = delta {
                *total = Some(total.unwrap_or_default().saturating_add(delta));
            }
        }

        if let Some(index) = index {
            let delta = self.by_step.entry(index).or_default().update(usage);
            add(&mut self.indexed_total.input_tokens, delta.input_tokens);
            add(&mut self.indexed_total.output_tokens, delta.output_tokens);
            add(&mut self.indexed_total.total_tokens, delta.total_tokens);
            self.total.update(&self.indexed_total);
        } else {
            // Without an index a report may duplicate a previously counted step.
            self.total.update(usage);
        }
    }
}
