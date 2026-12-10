use crate::{
    adapters::{
        github::publish::{PublicationSession, Publisher},
        terminate,
    },
    agent::{Agent, Outcome, Run, SessionEvent, TokenUsage},
    workflow::{AgentKind, AntigravitySettings},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env,
    ffi::CString,
    fs,
    os::unix::ffi::OsStrExt,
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

pub(crate) mod publication;
pub use publication::request_publication;

#[derive(Clone)]
pub struct Antigravity {
    executable: PathBuf,
    tracker_secret: Arc<str>,
    turn_timeout: Duration,
    publisher: Option<Arc<Publisher>>,
}

impl Antigravity {
    pub fn new(settings: &AntigravitySettings, tracker_secret: &str) -> Result<Self, String> {
        let path = &settings.executable;
        let executable = if path.is_absolute() {
            is_executable(path).then(|| path.clone())
        } else if path.file_name() == Some(path.as_os_str()) {
            env::var_os("PATH").and_then(|paths| {
                env::split_paths(&paths)
                    .filter_map(|directory| std::path::absolute(directory.join(path)).ok())
                    .find(|candidate| is_executable(candidate))
            })
        } else {
            None
        };
        Ok(Self {
            executable: executable.ok_or_else(|| {
                format!(
                    "Antigravity executable is unavailable (antigravity.executable): {}",
                    path.display()
                )
            })?,
            tracker_secret: tracker_secret.into(),
            turn_timeout: Duration::from_millis(settings.turn_timeout_ms),
            publisher: None,
        })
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
                && let Some(value) = env::var_os(name)
            {
                command.env(name, value);
            }
        }
        command
    }
}

fn is_executable(path: &Path) -> bool {
    if !fs::metadata(path).is_ok_and(|entry| entry.is_file()) {
        return false;
    }
    CString::new(path.as_os_str().as_bytes()).is_ok_and(|path| unsafe {
        libc::faccessat(libc::AT_FDCWD, path.as_ptr(), libc::X_OK, libc::AT_EACCESS) == 0
    })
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
            if *stop.borrow() {
                return Outcome::Cancelled;
            }
            if !run.cwd.is_absolute() || run.cwd.canonicalize().ok().as_ref() != Some(&run.cwd) {
                return Outcome::Permanent("invalid_session_directory");
            }
            let mut run = run;
            let channel = if let Some(publisher) = &agent.publisher {
                match publication::Channel::open(publisher.review_enabled()) {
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
            if let Some(outcome) = publication.handed_off {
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
                    Ok(Ok(())) => completed,
                    // A tracker read failure after local success cannot undo the work.
                    Ok(Err(Outcome::Transient(_))) if completed == Outcome::LocalHandoff => completed,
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
        read_stream(stdout, run.key, events),
        read_diagnostics(stderr),
    );
    let status = child
        .wait()
        .await
        .map_err(|_| Outcome::Transient("antigravity_wait_failed"))?;
    let diagnostics = diagnostics?;
    if let Some(blockage @ (Blockage::Permission | Blockage::Authentication)) = diagnostics {
        return Err(blockage.outcome());
    }
    if let Err(Outcome::QuotaExhausted(reset)) = stream {
        return Err(Blockage::Quota(reset)
            .max(diagnostics.unwrap_or(Blockage::Failure))
            .outcome());
    }
    if let Some(quota @ Blockage::Quota(_)) = diagnostics
        && !matches!(
            stream,
            Err(Outcome::Permanent(
                "antigravity_permission_denied" | "antigravity_authentication_required"
            ))
        )
    {
        return Err(quota.outcome());
    }
    stream?;
    if let Some(blockage) = diagnostics {
        return Err(blockage.outcome());
    }
    written.map_err(|_| Outcome::Transient("antigravity_input_closed"))?;
    if !status.success() {
        return Err(Outcome::Transient("antigravity_exit_failed"));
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
            Self::Authentication => Outcome::Permanent("antigravity_authentication_required"),
            Self::Permission => Outcome::Permanent("antigravity_permission_denied"),
            Self::Quota(reset) => Outcome::QuotaExhausted(reset),
            Self::Failure => Outcome::Transient("antigravity_diagnostic_error"),
        }
    }
}

fn blockage(text: &str) -> Option<Blockage> {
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
    } else if [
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
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
        || ((text.contains("headless") || text.contains("non-interactive"))
            && (text.contains("denied") || text.contains("approval")))
    {
        Some(Blockage::Permission)
    } else if [
        "individual quota reached",
        "quota exhausted",
        "quota has been exhausted",
        "quota_exhausted",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
    {
        Some(Blockage::Quota(quota_reset(&text)))
    } else if ["error:", "error ", "fatal:", "fatal "]
        .iter()
        .any(|prefix| text.trim_start().starts_with(prefix))
    {
        Some(Blockage::Failure)
    } else {
        None
    }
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
) -> Result<Option<Blockage>, Outcome> {
    let mut buffer = Vec::new();
    let mut blocked = None;
    while line(&mut stderr, &mut buffer).await? {
        let line = String::from_utf8_lossy(&buffer);
        let diagnostic = line
            .trim()
            .strip_prefix("AGY_ERROR: ")
            .and_then(|json| serde_json::from_str::<Value>(json).ok());
        let signal = if let Some(diagnostic) = diagnostic {
            [&diagnostic["status"], &diagnostic["short_error"]]
                .into_iter()
                .filter_map(|field| field.as_str().and_then(blockage))
                .max()
        } else {
            blockage(&line)
        };
        blocked = blocked.max(signal);
    }
    Ok(blocked)
}

async fn read_stream(
    mut stdout: impl AsyncBufRead + Unpin,
    key: u64,
    events: &mpsc::UnboundedSender<SessionEvent>,
) -> Result<(), Outcome> {
    let mut buffer = Vec::new();
    let mut terminal = None;
    let mut blocked = None;
    let mut tool_failed = false;
    let mut usage = StreamUsage::default();
    while line(&mut stdout, &mut buffer).await? {
        let message: Value = serde_json::from_slice(&buffer)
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
                let step = &message["step_update"];
                let error = &step["tool_info"]["error"];
                if !error.is_null() {
                    tool_failed = true;
                    for detail in [&error["type"], &error["message"], error] {
                        blocked = blocked.max(
                            detail
                                .as_str()
                                .and_then(blockage)
                                .filter(|signal| !matches!(signal, Blockage::Quota(_))),
                        );
                    }
                }
                let _ = events.send(SessionEvent::Activity { key });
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
                let result = &message["result"];
                let error = &result["error"];
                blocked = blocked.max(error.as_str().and_then(blockage));
                terminal = Some(match result["status"].as_str() {
                    Some("SUCCESS") if error.is_null() || error.as_str() == Some("") => Ok(()),
                    Some("WAITING") => Err(Outcome::Permanent("antigravity_waiting_for_input")),
                    _ => Err(Outcome::Transient("antigravity_result_failed")),
                });
                let _ = events.send(SessionEvent::Activity { key });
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
        return Err(blocked.outcome());
    }
    terminal.ok_or(Outcome::Transient("antigravity_missing_result"))??;
    if tool_failed {
        return Err(Outcome::Transient("antigravity_tool_failed"));
    }
    Ok(())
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
