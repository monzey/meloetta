use crate::tracker::{Attachment, Ticket};
use crate::workflow::AgentKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

pub const MAX_ACTIVITY_SUMMARY_CHARS: usize = 200;
pub const MAX_TURN_SUMMARY_CHARS: usize = 2_000;
pub const MAX_BLOCKED_EXCERPT_CHARS: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedReport {
    pub agent_kind: Option<AgentKind>,
    pub reason: String,
    pub excerpt: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Reviewed {
        verdict: Verdict,
        observations: String,
    },
    Completed,
    LocalHandoff,
    PublicationPending,
    HandedOff,
    ReviewReady,
    Transient(&'static str),
    Permanent(&'static str),
    QuotaExhausted(Option<OffsetDateTime>),
    Cancelled,
    WithDetail(Box<Outcome>, ErrorDetail),
}

impl Outcome {
    pub fn with_detail(self, detail: Option<ErrorDetail>) -> Self {
        match (self, detail) {
            (
                outcome @ (Self::Transient(_) | Self::Permanent(_) | Self::QuotaExhausted(_)),
                Some(detail),
            ) => Self::WithDetail(Box::new(outcome), detail),
            (outcome, _) => outcome,
        }
    }

    pub fn into_parts(self) -> (Self, Option<ErrorDetail>) {
        match self {
            Self::WithDetail(outcome, detail) => (*outcome, Some(detail)),
            outcome => (outcome, None),
        }
    }

    pub fn classification(&self) -> &Self {
        match self {
            Self::WithDetail(outcome, _) => outcome,
            outcome => outcome,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ErrorDetail(String);

impl ErrorDetail {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub(crate) struct Diagnostic<K> {
    pub kind: K,
    pub detail: Option<ErrorDetail>,
}

impl<K: Ord> Diagnostic<K> {
    pub fn keep(slot: &mut Option<Self>, kind: K, message: Option<&str>, secrets: &SecretRedactor) {
        if slot.as_ref().is_some_and(|current| kind < current.kind) {
            return;
        }
        let detail = message.and_then(|text| secrets.excerpt(text));
        if slot.as_ref().is_none_or(|current| {
            kind > current.kind || (current.detail.is_none() && detail.is_some())
        }) {
            *slot = Some(Self { kind, detail });
        }
    }

    pub fn outcome(self, classify: impl FnOnce(K) -> Outcome) -> Outcome {
        classify(self.kind).with_detail(self.detail)
    }
}

#[derive(Clone, Default)]
pub struct SecretRedactor(Arc<[String]>);

impl SecretRedactor {
    pub fn new(secrets: impl IntoIterator<Item = String>) -> Self {
        let mut secrets: Vec<_> = secrets
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect();
        secrets.sort_unstable();
        secrets.dedup();
        Self(secrets.into())
    }

    pub(crate) fn redact<'a>(&self, raw: &'a str) -> Cow<'a, str> {
        let mut ranges: Vec<_> = self
            .0
            .iter()
            .flat_map(|secret| {
                raw.match_indices(secret)
                    .map(|(start, value)| (start, start + value.len()))
            })
            .collect();
        if ranges.is_empty() {
            return Cow::Borrowed(raw);
        }
        ranges.sort_unstable();
        let mut redacted = String::new();
        let (mut start, mut end) = ranges[0];
        let mut written = 0;
        for (next_start, next_end) in ranges.into_iter().skip(1) {
            if next_start < end {
                end = end.max(next_end);
            } else {
                redacted.push_str(&raw[written..start]);
                redacted.push_str("[REDACTED]");
                written = end;
                (start, end) = (next_start, next_end);
            }
        }
        redacted.push_str(&raw[written..start]);
        redacted.push_str("[REDACTED]");
        redacted.push_str(&raw[end..]);
        Cow::Owned(redacted)
    }

    pub fn excerpt(&self, raw: &str) -> Option<ErrorDetail> {
        // Match literal values before removing controls, then check the cleaned text as well.
        let cleaned: String = self
            .redact(raw)
            .chars()
            .filter(|ch| !ch.is_control() || ch.is_whitespace())
            .collect();
        let sanitized = sanitize_summary(&self.redact(&cleaned), usize::MAX)?;
        let escaped = sanitized.replace("<!--", "&lt;!--");
        Some(ErrorDetail(truncate_chars(
            &escaped,
            MAX_BLOCKED_EXCERPT_CHARS,
        )))
    }

    pub(crate) fn redact_fields(&self, value: &mut Value) {
        match value {
            Value::String(text) => {
                if let Cow::Owned(redacted) = self.redact(text) {
                    *text = redacted;
                }
            }
            Value::Array(values) => values
                .iter_mut()
                .for_each(|value| self.redact_fields(value)),
            Value::Object(fields) => fields
                .values_mut()
                .for_each(|value| self.redact_fields(value)),
            _ => {}
        }
    }
}

#[derive(Clone, Default)]
pub struct PreparedPrompt {
    inner: Arc<Mutex<Option<PreparedBody>>>,
}

#[derive(Clone)]
struct PreparedBody {
    prompt: String,
    attachments: Vec<Attachment>,
}

impl PreparedPrompt {
    pub fn set(&self, prompt: String, attachments: Vec<Attachment>) {
        if let Ok(mut slot) = self.inner.lock() {
            *slot = Some(PreparedBody {
                prompt,
                attachments,
            });
        }
    }
}

pub struct Run {
    pub review_target: Option<ReviewTarget>,
    pub key: u64,
    pub agent_kind: AgentKind,
    pub ticket: Ticket,
    pub cwd: PathBuf,
    pub prompt: String,
    pub max_turns: u64,
    pub secrets: SecretRedactor,
    pub prepared: PreparedPrompt,
}

impl Run {
    /// Replace the prompt once the workspace images are ready. An empty slot keeps the current prompt.
    pub fn apply_prepared_prompt(&mut self) {
        let Ok(mut slot) = self.prepared.inner.lock() else {
            return;
        };
        if let Some(body) = slot.take() {
            self.prompt = body.prompt;
            self.ticket.attachments = body.attachments;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

impl TokenUsage {
    /// Retain the highest absolute reading for each counter and return its increase.
    pub(crate) fn update(&mut self, usage: &Self) -> Self {
        fn increase(previous: &mut Option<u64>, next: Option<u64>) -> Option<u64> {
            let next = next?;
            let current = previous.unwrap_or_default();
            *previous = Some(current.max(next));
            Some(next.saturating_sub(current))
        }

        Self {
            input_tokens: increase(&mut self.input_tokens, usage.input_tokens),
            output_tokens: increase(&mut self.output_tokens, usage.output_tokens),
            total_tokens: increase(&mut self.total_tokens, usage.total_tokens),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.input_tokens.is_none() && self.output_tokens.is_none() && self.total_tokens.is_none()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CiStatus {
    Unknown,
    Pending,
    Success,
    Failed,
}

#[derive(Debug)]
pub struct CiObservation {
    pub status: CiStatus,
    pub observed_at: OffsetDateTime,
    pub run_url: Option<String>,
}

pub struct ReviewObservation {
    pub pull_url: String,
    pub commit: String,
    pub awaiting_review: bool,
    pub ci: Option<CiObservation>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReviewTarget {
    pub number: u64,
    pub pull_url: String,
    pub commit: String,
}

impl ReviewTarget {
    pub fn observation(
        &self,
        awaiting_review: bool,
        ci: Option<CiObservation>,
    ) -> ReviewObservation {
        ReviewObservation {
            pull_url: self.pull_url.clone(),
            commit: self.commit.clone(),
            awaiting_review,
            ci,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeConflict {
    pub base: String,
    pub base_sha: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewOutcome {
    Waiting,
    Conflicting(MergeConflict),
    Ready,
    Failed,
    Changed,
    Withdrawn,
    Blocked,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    ChangesRequested,
}

pub struct ReviewCheck {
    pub ci: Option<CiObservation>,
    pub outcome: ReviewOutcome,
}

pub struct ReadyReview {
    pub identifier: String,
    pub target: ReviewTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Command,
    File,
    Tool,
    Message,
    Thinking,
    Lifecycle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStatus {
    Running,
    Completed,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActivityStep {
    pub kind: ActivityKind,
    pub summary: String,
    pub status: Option<ActivityStatus>,
    pub at: String,
}

impl ActivityStep {
    pub fn new(kind: ActivityKind, summary: &str, status: Option<ActivityStatus>) -> Option<Self> {
        let summary = sanitize_summary(summary, MAX_ACTIVITY_SUMMARY_CHARS)?;
        Some(Self {
            kind,
            summary,
            status,
            at: now_rfc3339(),
        })
    }
}

pub(crate) fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("UTC timestamp in RFC 3339 range")
}

pub fn sanitize_summary(raw: &str, max_chars: usize) -> Option<String> {
    if max_chars == 0 {
        return None;
    }
    let cleaned = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>();
    let redacted = redact_secrets(&cleaned);
    let collapsed = redacted.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    Some(truncate_chars(&collapsed, max_chars))
}

pub fn sanitize_turn_summary(raw: &str) -> Option<String> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    for line in normalized.lines() {
        let cleaned = line
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect::<String>();
        let redacted = redact_secrets(&cleaned);
        lines.push(redacted.trim_end().to_owned());
    }
    let joined = lines.join("\n");
    let trimmed = joined.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(truncate_chars(trimmed, MAX_TURN_SUMMARY_CHARS))
}

pub fn sanitize_blocked_excerpt(raw: &str) -> Option<String> {
    SecretRedactor::default()
        .excerpt(raw)
        .map(|detail| detail.0)
}

pub fn relative_path_summary(raw: &str, cwd: Option<&Path>) -> Option<String> {
    let trimmed = raw.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    let normalized = if path.is_absolute() {
        let stripped = cwd.and_then(|root| {
            path.strip_prefix(root).ok().or_else(|| {
                root.canonicalize()
                    .ok()
                    .and_then(|canonical| path.strip_prefix(&canonical).ok())
            })
        });
        match stripped {
            Some(rel) => rel.to_string_lossy().into_owned(),
            None => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())?,
        }
    } else {
        let mut s = trimmed;
        while let Some(rest) = s.strip_prefix("./") {
            s = rest;
        }
        if Path::new(s)
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            Path::new(s)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())?
        } else {
            s.to_owned()
        }
    };
    sanitize_summary(&normalized, MAX_ACTIVITY_SUMMARY_CHARS)
}

pub(crate) fn extract_agent_tool_name(command: &str) -> Option<&'static str> {
    if !command.contains("agent-tool") {
        return None;
    }
    ["github_publish", "github_handoff", "github_review_feedback"]
        .into_iter()
        .find(|tool| command.contains(tool))
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    if max_chars <= 1 {
        return "…".into();
    }
    let prefix: String = text.chars().take(max_chars - 1).collect();
    format!("{}…", prefix.trim_end())
}

pub(crate) fn redact_secrets(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut redact_next_word = false;
    let mut chars = text.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch.is_whitespace() {
            output.push(ch);
            continue;
        }
        let mut end = start + ch.len_utf8();
        while let Some(&(next_idx, next_ch)) = chars.peek() {
            if next_ch.is_whitespace() {
                break;
            }
            end = next_idx + next_ch.len_utf8();
            chars.next();
        }
        let token = &text[start..end];
        if redact_next_word {
            output.push_str("[REDACTED]");
            redact_next_word = false;
            continue;
        }
        let stripped = token.trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | ',' | ';' | ')' | '(' | '[' | ']' | '{' | '}'
            )
        });
        if stripped.eq_ignore_ascii_case("bearer")
            || stripped.eq_ignore_ascii_case("basic")
            || stripped.eq_ignore_ascii_case("authorization:")
        {
            output.push_str(token);
            if stripped.eq_ignore_ascii_case("bearer") || stripped.eq_ignore_ascii_case("basic") {
                redact_next_word = true;
            }
            continue;
        }
        output.push_str(&redact_token(token));
    }
    output
}

fn redact_token(token: &str) -> String {
    // URLs with embedded userinfo (e.g. https://user:secret@host/path)
    if let Some(scheme_pos) = token.find("://") {
        let rest = &token[scheme_pos + 3..];
        let path_start = rest.find('/').unwrap_or(rest.len());
        let authority = &rest[..path_start];
        if let Some(at_pos) = authority.rfind('@') {
            let prefix = &token[..scheme_pos + 3];
            let suffix = &rest[at_pos..];
            return format!("{prefix}[REDACTED]{suffix}");
        }
    }

    // KEY=VALUE or --flag=VALUE assignments with sensitive key names
    if let Some(eq_pos) = token.find('=') {
        let key = &token[..eq_pos];
        let value = &token[eq_pos + 1..];
        if !value.is_empty() && is_sensitive_key(key) {
            return format!("{key}=[REDACTED]");
        }
    }

    let trimmed = token.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | ',' | ';' | ')' | '(' | '[' | ']' | '{' | '}'
        )
    });
    if is_known_secret_value(trimmed) {
        return "[REDACTED]".into();
    }

    token.to_owned()
}

fn is_sensitive_key(key: &str) -> bool {
    let upper = key
        .trim_start_matches(['-', '\'', '"'])
        .to_ascii_uppercase();
    [
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "APIKEY",
        "API-KEY",
        "AUTH",
        "CREDENTIAL",
        "COOKIE",
        "PRIVATE_KEY",
        "PRIVATE-KEY",
    ]
    .iter()
    .any(|needle| upper.contains(needle))
}

fn is_known_secret_value(value: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "sk-",
        "xai-",
        "AKIA",
    ];
    PREFIXES
        .iter()
        .any(|prefix| value.starts_with(prefix) && value.len() >= prefix.len() + 6)
}

#[derive(Debug, PartialEq, Eq)]
pub enum TurnDecision {
    Continue,
    Finish,
}

pub enum SessionEvent {
    Activity {
        key: u64,
        step: Option<ActivityStep>,
        turn_summary: Option<String>,
    },
    Started {
        key: u64,
        session_id: String,
    },
    Metrics {
        key: u64,
        usage: TokenUsage,
        rate_limits: Option<Map<String, Value>>,
    },
    ReportedDuration {
        key: u64,
        duration: Duration,
    },
    HandoffStarted {
        key: u64,
        ready: oneshot::Sender<()>,
    },
    HandoffFailed {
        key: u64,
    },
    TrackReview {
        key: u64,
        target: ReviewTarget,
    },
    ReviewObserved {
        key: u64,
        observation: ReviewObservation,
    },
    TurnCompleted {
        key: u64,
        reply: oneshot::Sender<Result<TurnDecision, Outcome>>,
    },
    Finished {
        key: u64,
        outcome: Outcome,
        finished_at: Instant,
    },
}

impl SessionEvent {
    pub fn activity(key: u64) -> Self {
        Self::Activity {
            key,
            step: None,
            turn_summary: None,
        }
    }

    pub fn activity_step(key: u64, step: ActivityStep) -> Self {
        Self::Activity {
            key,
            step: Some(step),
            turn_summary: None,
        }
    }

    pub fn activity_summary(key: u64, step: Option<ActivityStep>, turn_summary: String) -> Self {
        Self::Activity {
            key,
            step,
            turn_summary: Some(turn_summary),
        }
    }
}

pub trait Agent {
    fn diagnostic_secrets(&self) -> SecretRedactor {
        SecretRedactor::default()
    }

    fn supports_publication(&self, _kind: AgentKind) -> bool {
        false
    }

    /// Only a confirmed closure can retire a dashboard result.
    fn pull_closed(&self, _url: &str) -> impl Future<Output = Result<bool, String>> + Send {
        async { Ok(false) }
    }

    fn ready_reviews(&self) -> impl Future<Output = Result<Vec<ReadyReview>, String>> + Send {
        async { Ok(Vec::new()) }
    }

    fn check_ready_review(
        &self,
        _ticket: &Ticket,
        _cwd: &Path,
        _target: &ReviewTarget,
        _reactivating: bool,
    ) -> impl Future<Output = ReviewOutcome> + Send {
        async { ReviewOutcome::Blocked }
    }

    /// Return whether the reactivated draft still needs conflict resolution.
    fn reactivate_review(
        &self,
        _ticket: &Ticket,
        _cwd: &Path,
        _target: &ReviewTarget,
        _conflict: Option<&MergeConflict>,
    ) -> impl Future<Output = Result<bool, ReviewOutcome>> + Send {
        async { Err(ReviewOutcome::Blocked) }
    }

    /// Verify the publication and checks without performing the handoff.
    fn inspect_review(
        &self,
        _ticket: &Ticket,
        _cwd: &Path,
        _target: &ReviewTarget,
    ) -> impl Future<Output = Option<ReviewCheck>> + Send {
        async { None }
    }

    fn follow_review(
        &self,
        _ticket: &Ticket,
        _cwd: &Path,
        _target: &ReviewTarget,
    ) -> impl Future<Output = Option<ReviewCheck>> + Send {
        async { None }
    }

    fn sync_review_base(
        &self,
        _cwd: &Path,
        _conflict: &MergeConflict,
    ) -> impl Future<Output = Result<String, String>> + Send {
        async { Err("base synchronization is unavailable".into()) }
    }

    fn report_blocked(
        &self,
        _ticket: &Ticket,
        _report: &BlockedReport,
    ) -> impl Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_summary_normalizes_truncates_utf8_and_redacts_secrets() {
        let input = "  MELOETTA_GITHUB_TOKEN=ghp_1234567890abcdef curl -H 'Authorization: Bearer secret_jwt_token' https://alice:topsecret@example.com/repo   cargo\ttest\n--locked  ";
        let summary = sanitize_summary(input, MAX_ACTIVITY_SUMMARY_CHARS).unwrap();
        assert!(!summary.contains("ghp_1234567890abcdef"));
        assert!(!summary.contains("secret_jwt_token"));
        assert!(!summary.contains("topsecret"));
        assert!(summary.contains("MELOETTA_GITHUB_TOKEN=[REDACTED]"));
        assert!(summary.contains("Bearer [REDACTED]"));
        assert!(summary.contains("https://[REDACTED]@example.com/repo"));
        assert!(summary.contains("cargo test --locked"));

        let long = "é".repeat(250);
        let truncated = sanitize_summary(&long, MAX_ACTIVITY_SUMMARY_CHARS).unwrap();
        assert_eq!(truncated.chars().count(), MAX_ACTIVITY_SUMMARY_CHARS);
        assert!(truncated.ends_with('…'));

        assert_eq!(
            sanitize_summary("   \n\t  ", MAX_ACTIVITY_SUMMARY_CHARS),
            None
        );
    }

    #[test]
    fn sanitize_turn_summary_preserves_lines_redacts_and_bounds_length() {
        let input = "Ligne 1\r\nAPI_KEY=sk-1234567890abcdef\r\nLigne 3";
        let sanitized = sanitize_turn_summary(input).unwrap();
        assert_eq!(sanitized, "Ligne 1\nAPI_KEY=[REDACTED]\nLigne 3");

        let huge = "a".repeat(MAX_TURN_SUMMARY_CHARS + 500);
        let bounded = sanitize_turn_summary(&huge).unwrap();
        assert_eq!(bounded.chars().count(), MAX_TURN_SUMMARY_CHARS);
        assert!(bounded.ends_with('…'));
    }

    #[test]
    fn sanitize_blocked_excerpt_redacts_escapes_comments_and_bounds_length() {
        let input = "<!-- meloetta:blocked -->\nAuthorization: Bearer topsecret\nMELOETTA_GITHUB_PUBLISH_TOKEN=ghp_1234567890abcdef";
        let excerpt = sanitize_blocked_excerpt(input).unwrap();
        assert!(!excerpt.contains("<!--"));
        assert!(excerpt.contains("&lt;!-- meloetta:blocked -->"));
        assert!(!excerpt.contains("topsecret"));
        assert!(!excerpt.contains("ghp_1234567890abcdef"));
        assert!(excerpt.contains("Bearer [REDACTED]"));
        assert!(excerpt.contains("MELOETTA_GITHUB_PUBLISH_TOKEN=[REDACTED]"));

        let huge = "é".repeat(MAX_BLOCKED_EXCERPT_CHARS + 100);
        let bounded = sanitize_blocked_excerpt(&huge).unwrap();
        assert_eq!(bounded.chars().count(), MAX_BLOCKED_EXCERPT_CHARS);
        assert!(bounded.ends_with('…'));
        assert_eq!(sanitize_blocked_excerpt("   \n\t "), None);
    }

    #[test]
    fn diagnostic_redacts_exact_values_before_normalization_and_truncation() {
        let secrets = SecretRedactor::new([
            "".into(),
            " opaque!credential@value ".into(),
            "second\tvalue".into(),
            "starts-with".into(),
            "with-overlap".into(),
        ]);
        assert_eq!(
            secrets
                .excerpt(" opaque!credential@value ")
                .unwrap()
                .as_str(),
            "[REDACTED]"
        );
        let raw = "second\tvalue\nstarts-with-overlap\u{1b}";
        assert_eq!(
            secrets.excerpt(raw).unwrap().as_str(),
            "[REDACTED] [REDACTED]"
        );
        let raw = format!("{} opaque!credential@value ", "é".repeat(494));
        let detail = secrets.excerpt(&raw).unwrap();
        assert_eq!(detail.as_str(), format!("{}[REDA…", "é".repeat(494)));
        assert_eq!(detail.as_str().chars().count(), MAX_BLOCKED_EXCERPT_CHARS);
        assert!(detail.as_str().chars().all(|ch| !ch.is_control()));
    }

    #[test]
    fn relative_path_summary_strips_workspace_and_hides_external_paths() {
        let cwd = Path::new("/tmp/workspaces/GH-40");
        assert_eq!(
            relative_path_summary("/tmp/workspaces/GH-40/src/dashboard.rs", Some(cwd)).as_deref(),
            Some("src/dashboard.rs")
        );
        assert_eq!(
            relative_path_summary("./src/orchestrator.rs", Some(cwd)).as_deref(),
            Some("src/orchestrator.rs")
        );
        assert_eq!(
            relative_path_summary("/etc/shadow", Some(cwd)).as_deref(),
            Some("shadow")
        );
        assert_eq!(
            relative_path_summary("../../secrets/key.pem", Some(cwd)).as_deref(),
            Some("key.pem")
        );
    }

    #[test]
    fn extract_agent_tool_name_identifies_publication_tools() {
        assert_eq!(
            extract_agent_tool_name(
                "'/usr/bin/meloetta' agent-tool '/tmp/mlt-123/rpc' github_publish '{\"commit\":\"abc\"}'"
            ),
            Some("github_publish")
        );
        assert_eq!(extract_agent_tool_name("cargo test --locked"), None);
    }
}
