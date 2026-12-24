//! Projection of the orchestrator and its same-origin local HTTP interface.

use crate::{
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, CiStatus, ReviewObservation, TokenUsage,
        redact_secrets, sanitize_turn_summary,
    },
    orchestrator::DrainHandle,
    tracker::Ticket,
    workflow::AgentKind,
    workspace::{GitOverview, Workspaces},
};
use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{Path, State},
    http::{HeaderMap, HeaderName, StatusCode, header},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    convert::Infallible,
    io,
    net::Ipv4Addr,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot, watch},
    time::Instant,
};

pub const MAX_ACTIVITY_STEPS: usize = 50;
const MAX_RECENT_RESULTS: usize = 50;
const MAX_OPERATOR_BODY_BYTES: usize = 1024;
const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

pub(crate) struct RefreshGuard {
    pending: Arc<AtomicBool>,
}

impl Drop for RefreshGuard {
    fn drop(&mut self) {
        self.pending.store(false, Ordering::Release);
    }
}

pub(crate) enum OperatorCommand {
    Retry {
        identifier: String,
        clear_local_handoff: bool,
        reply: oneshot::Sender<RetryCommandResult>,
    },
    Refresh(RefreshGuard),
}

pub(crate) enum RetryCommandResult {
    Accepted {
        issue_id: String,
        issue_identifier: String,
        previous_state: &'static str,
        cleared_local_handoff: bool,
    },
    NotFound,
    AlreadyRunning,
    NotRetryable,
    Failed(String),
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Totals {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub runtime: Duration,
}

impl Totals {
    pub fn add_usage(&mut self, usage: TokenUsage) {
        self.add(Self {
            input_tokens: usage.input_tokens.unwrap_or_default(),
            output_tokens: usage.output_tokens.unwrap_or_default(),
            total_tokens: usage.total_tokens.unwrap_or_default(),
            runtime: Duration::ZERO,
        });
    }

    fn add(&mut self, other: Self) {
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
        self.total_tokens = self.total_tokens.saturating_add(other.total_tokens);
        self.runtime = self.runtime.saturating_add(other.runtime);
    }

    pub fn sum(totals: &HashMap<AgentKind, Self>) -> Self {
        let mut sum = Self::default();
        for &total in totals.values() {
            sum.add(total);
        }
        sum
    }

    fn json(self) -> serde_json::Value {
        json!({
            "input_tokens": self.input_tokens,
            "output_tokens": self.output_tokens,
            "total_tokens": self.total_tokens,
            "seconds_running": self.runtime.as_secs_f64(),
        })
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct Stamp {
    event: String,
    at: String,
    reason: Option<String>,
}

impl Stamp {
    fn new(event: &'static str, reason: Option<&str>) -> Self {
        Self {
            event: event.into(),
            at: date(OffsetDateTime::now_utc()),
            reason: reason.map(str::to_owned),
        }
    }
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
struct Ci {
    status: CiStatus,
    observed_at: String,
    run_url: Option<String>,
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
struct Review {
    pull_url: String,
    commit: String,
    awaiting_review: bool,
    ci: Option<Ci>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
struct AttemptSummary {
    agent_kind: AgentKind,
    seconds_running: f64,
}

#[derive(Clone, PartialEq, Serialize)]
struct Issue {
    issue_id: String,
    issue_identifier: String,
    issue_title: String,
    issue_url: Option<String>,
    last_event: Stamp,
    last_result: Option<Stamp>,
    last_attempt: Option<AttemptSummary>,
    #[serde(skip)]
    last_error: Option<String>,
    review: Option<Review>,
    current_activity: Option<ActivityStep>,
    #[serde(skip)]
    activity: VecDeque<ActivityStep>,
    #[serde(skip)]
    last_turn_summary: Option<String>,
    #[serde(skip)]
    workspace: Option<Workspaces>,
}

#[derive(Deserialize, Serialize)]
struct SavedStamp {
    event: String,
    at: String,
}

impl From<&Stamp> for SavedStamp {
    fn from(stamp: &Stamp) -> Self {
        Self {
            event: stamp.event.clone(),
            at: stamp.at.clone(),
        }
    }
}

impl From<SavedStamp> for Stamp {
    fn from(stamp: SavedStamp) -> Self {
        Self {
            event: stamp.event,
            at: stamp.at,
            reason: None,
        }
    }
}

/// Only ticket metadata and structured outcomes are part of the disk format.
#[derive(Deserialize, Serialize)]
pub(crate) struct SavedIssue {
    issue_id: String,
    issue_identifier: String,
    issue_title: String,
    issue_url: Option<String>,
    last_event: SavedStamp,
    last_result: SavedStamp,
    last_attempt: Option<AttemptSummary>,
    review: Option<Review>,
}

impl SavedIssue {
    fn from_issue(issue: &Issue) -> Option<Self> {
        Some(Self {
            issue_id: issue.issue_id.clone(),
            issue_identifier: issue.issue_identifier.clone(),
            issue_title: persisted_title(&issue.issue_title),
            issue_url: issue.issue_url.as_deref().and_then(persisted_url),
            last_event: (&issue.last_event).into(),
            last_attempt: issue.last_attempt,
            last_result: issue.last_result.as_ref()?.into(),
            review: issue.review.clone().and_then(persisted_review),
        })
    }

    fn into_issue(self) -> Issue {
        Issue {
            issue_id: self.issue_id,
            issue_identifier: self.issue_identifier,
            issue_title: self.issue_title,
            issue_url: self.issue_url.as_deref().and_then(persisted_url),
            last_event: self.last_event.into(),
            last_result: Some(self.last_result.into()),
            last_attempt: self.last_attempt,
            last_error: None,
            review: self.review.and_then(persisted_review),
            current_activity: None,
            activity: VecDeque::new(),
            last_turn_summary: None,
            workspace: None,
        }
    }
}

fn summary_extends(previous: &str, next: &str) -> bool {
    let previous = previous.trim_end_matches('…').trim_end();
    let next = next.trim_end_matches('…').trim_end();
    !previous.is_empty() && (next == previous || next.starts_with(previous))
}

/// Updates `last` in place when `step` continues it. Returns false when `step` is a new row.
fn coalesce_activity(last: &mut ActivityStep, step: &ActivityStep) -> bool {
    if last.kind == step.kind && last.summary == step.summary && last.status == step.status {
        last.at = step.at.clone();
        return true;
    }
    let open = matches!(last.status, None | Some(ActivityStatus::Running));
    let terminal = matches!(
        step.status,
        Some(ActivityStatus::Completed | ActivityStatus::Failed)
    );
    if last.kind == step.kind && last.summary == step.summary && open && terminal {
        last.status = step.status;
        last.at = step.at.clone();
        return true;
    }
    if last.kind == ActivityKind::Thinking
        && step.kind == ActivityKind::Thinking
        && last.status == Some(ActivityStatus::Running)
        && summary_extends(&last.summary, &step.summary)
    {
        last.summary = step.summary.clone();
        last.status = step.status;
        last.at = step.at.clone();
        return true;
    }
    if last.kind == ActivityKind::Message
        && step.kind == ActivityKind::Message
        && last.summary == step.summary
    {
        if open {
            last.status = step.status;
        }
        last.at = step.at.clone();
        return true;
    }
    false
}

fn apply_activity(timeline: &mut VecDeque<ActivityStep>, step: ActivityStep) {
    if let Some(last) = timeline.back_mut()
        && coalesce_activity(last, &step)
    {
        return;
    }
    if timeline.len() >= MAX_ACTIVITY_STEPS {
        timeline.pop_front();
    }
    timeline.push_back(step);
}

/// Replays steps with the same in-place rules as the dashboard timeline.
pub fn fold_activity(steps: impl IntoIterator<Item = ActivityStep>) -> Vec<ActivityStep> {
    let mut timeline = VecDeque::new();
    for step in steps {
        apply_activity(&mut timeline, step);
    }
    timeline.into_iter().collect()
}

impl Issue {
    fn push_activity(&mut self, step: ActivityStep) {
        apply_activity(&mut self.activity, step.clone());
        self.current_activity = Some(step);
    }
}

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct Active {
    #[serde(skip)]
    pub issue_id: String,
    pub state: String,
    pub session_id: Option<String>,
    pub agent_kind: AgentKind,
    pub resumed_from: Option<AgentKind>,
    pub resume_reason: Option<String>,
    pub quota_retry_at: Option<String>,
    pub attempt: u32,
    pub turn_count: u64,
    pub max_turns: u64,
    pub started_at: String,
    pub tokens: Option<TokenUsage>,
    pub phase: &'static str,
    #[serde(skip)]
    pub started: Instant,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Retry {
    pub issue_id: String,
    pub attempt: u32,
    pub due: Instant,
    pub due_at: String,
    pub reason: String,
    pub agent_kind: Option<AgentKind>,
}

#[derive(Default, PartialEq)]
struct Projection {
    issues: BTreeMap<String, Issue>,
    draining: Option<usize>,
    pub running: Vec<Active>,
    pub retrying: Vec<Retry>,
    pub retryable: HashSet<String>,
    pub metrics_by_agent: HashMap<AgentKind, Totals>,
    pub rate_limits: Option<Map<String, Value>>,
    slots_configured: u64,
    workflow_tracker: String,
    workflow_path: String,
    workflow_agents: Vec<String>,
}

#[derive(Serialize)]
struct ActiveRow<'a> {
    #[serde(flatten)]
    issue: &'a Issue,
    #[serde(flatten)]
    attempt: &'a Active,
    seconds_running: f64,
}

#[derive(Serialize)]
struct RetryRow<'a> {
    #[serde(flatten)]
    issue: &'a Issue,
    attempt: u32,
    due_at: &'a str,
    delay_ms: u64,
    reason: &'a str,
    agent_kind: Option<AgentKind>,
}

#[derive(Serialize)]
struct IssueDetail<'a> {
    #[serde(flatten)]
    issue: &'a Issue,
    running: Option<ActiveRow<'a>>,
    retry: Option<RetryRow<'a>>,
    retryable: bool,
    activity: Vec<&'a ActivityStep>,
    last_turn_summary: Option<&'a str>,
    last_error: Option<&'a str>,
    git: Option<GitOverview>,
}

pub(crate) struct Dashboard {
    sender: watch::Sender<Arc<Projection>>,
    issues: BTreeMap<String, Issue>,
    recent_results: VecDeque<String>,
    pub observability_dirty: bool,
    slots_configured: u64,
    workflow_tracker: String,
    workflow_path: String,
    workflow_agents: Vec<String>,
}

impl Dashboard {
    pub fn projection() -> Self {
        Self {
            sender: watch::Sender::new(Arc::new(Projection::default())),
            issues: BTreeMap::new(),
            recent_results: VecDeque::new(),
            observability_dirty: false,
            slots_configured: 0,
            workflow_tracker: String::new(),
            workflow_path: String::new(),
            workflow_agents: Vec::new(),
        }
    }

    pub(crate) fn note_context(
        &mut self,
        tracker: String,
        path: String,
        agents: Vec<String>,
        slots_configured: u64,
    ) {
        self.workflow_tracker = tracker;
        self.workflow_path = path;
        self.workflow_agents = agents;
        self.slots_configured = slots_configured;
    }

    #[cfg(test)]
    pub fn new() -> (Self, DashboardState) {
        Self::with_commands(None)
    }

    #[cfg(test)]
    fn with_commands(commands: Option<mpsc::Sender<OperatorCommand>>) -> (Self, DashboardState) {
        let dashboard = Self::projection();
        let state = dashboard.subscribe(commands, None);
        (dashboard, state)
    }

    pub fn subscribe(
        &self,
        commands: Option<mpsc::Sender<OperatorCommand>>,
        drain: Option<DrainHandle>,
    ) -> DashboardState {
        DashboardState {
            projection: self.sender.subscribe(),
            commands,
            drain,
            refresh_pending: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn has_subscribers(&self) -> bool {
        self.sender.receiver_count() > 0
    }

    pub fn recent_results(&self) -> Vec<SavedIssue> {
        self.recent_results
            .iter()
            .filter_map(|id| self.issues.get(id).and_then(SavedIssue::from_issue))
            .collect()
    }

    pub fn result_checks(&self) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.recent_results.iter().filter_map(|id| {
            let issue = self.issues.get(id)?;
            Some((
                id.as_str(),
                issue.issue_identifier.as_str(),
                issue.review.as_ref().map(|r| r.pull_url.as_str()),
            ))
        })
    }

    pub fn retire_results(&mut self, closed: &HashSet<String>) {
        if closed.is_empty() {
            return;
        }
        self.recent_results.retain(|id| !closed.contains(id));
        for id in closed {
            self.issues.remove(id);
        }
        self.observability_dirty = true;
    }

    pub fn restore_results(&mut self, results: Vec<SavedIssue>) {
        self.issues.clear();
        self.recent_results.clear();
        for result in results {
            if self.recent_results.len() == MAX_RECENT_RESULTS {
                break;
            }
            if let std::collections::btree_map::Entry::Vacant(entry) =
                self.issues.entry(result.issue_id.clone())
            {
                self.recent_results.push_back(result.issue_id.clone());
                entry.insert(result.into_issue());
            }
        }
        self.observability_dirty = false;
    }

    pub fn has_identifier(&self, identifier: &str) -> bool {
        self.issues
            .values()
            .any(|issue| issue.issue_identifier == identifier)
    }

    fn ensure_issue(&mut self, ticket: &Ticket, stamp: Stamp) -> &mut Issue {
        let issue = self
            .issues
            .entry(ticket.id.clone())
            .or_insert_with(|| Issue {
                issue_id: ticket.id.clone(),
                issue_identifier: ticket.identifier.clone(),
                issue_title: ticket.title.clone(),
                issue_url: None,
                last_event: stamp.clone(),
                last_result: None,
                last_attempt: None,
                last_error: None,
                review: None,
                current_activity: None,
                activity: VecDeque::new(),
                last_turn_summary: None,
                workspace: None,
            });
        if !ticket.title.trim().is_empty() {
            issue.issue_title = ticket.title.clone();
        }
        if let Some(url) = ticket.url.as_deref().and_then(public_url) {
            issue.issue_url = Some(url);
        }
        issue
    }

    pub fn record(
        &mut self,
        ticket: &Ticket,
        event: &'static str,
        reason: Option<&str>,
        result: bool,
    ) {
        let step = lifecycle_step(event, reason);
        self.record_with_step(ticket, event, reason, result, step);
    }

    pub fn record_result(
        &mut self,
        ticket: &Ticket,
        event: &'static str,
        reason: Option<&str>,
        error_detail: Option<&str>,
        agent_kind: AgentKind,
        duration: Duration,
    ) {
        self.record(ticket, event, reason, true);
        if let Some(issue) = self.issues.get_mut(&ticket.id) {
            issue.last_attempt = Some(AttemptSummary {
                agent_kind,
                seconds_running: duration.as_secs_f64(),
            });
            issue.last_error = error_detail.map(str::to_owned);
        }
    }

    fn record_with_step(
        &mut self,
        ticket: &Ticket,
        event: &'static str,
        reason: Option<&str>,
        result: bool,
        step: Option<ActivityStep>,
    ) {
        let subscribed = self.has_subscribers();
        let stamp = Stamp::new(event, reason);
        let issue = self.ensure_issue(ticket, stamp.clone());
        if result {
            issue.last_result = Some(stamp.clone());
            issue.last_error = None;
        }
        issue.last_event = stamp;
        if subscribed && let Some(step) = step {
            issue.push_activity(step);
        }
        if result {
            self.recent_results.retain(|id| id != &ticket.id);
            self.recent_results.push_front(ticket.id.clone());
            self.recent_results.truncate(MAX_RECENT_RESULTS);
        }
        self.observability_dirty |= self.recent_results.contains(&ticket.id);
    }

    pub fn record_launch(
        &mut self,
        ticket: &Ticket,
        agent_kind: AgentKind,
        resumed_from: Option<AgentKind>,
        workspace: Workspaces,
    ) {
        let summary = match resumed_from {
            Some(previous) if previous != agent_kind => format!(
                "Bascule d’agent : {} → {}",
                agent_label(previous),
                agent_label(agent_kind)
            ),
            _ => format!("Tentative lancée ({})", agent_label(agent_kind)),
        };
        let step = ActivityStep::new(
            ActivityKind::Lifecycle,
            &summary,
            Some(ActivityStatus::Running),
        );
        self.record_with_step(ticket, "attempt_launched", None, false, step);
        if let Some(issue) = self.issues.get_mut(&ticket.id) {
            issue.workspace = Some(workspace);
        }
    }

    pub fn attach_workspace(&mut self, ticket: &Ticket, workspace: Workspaces) {
        if let Some(issue) = self.issues.get_mut(&ticket.id) {
            issue.workspace = Some(workspace);
        }
    }

    pub fn record_activity(&mut self, ticket: &Ticket, step: ActivityStep) {
        self.record_with_step(ticket, "agent_activity", None, false, Some(step));
    }

    pub fn record_turn_summary(&mut self, ticket: &Ticket, summary: String) {
        if !self.has_subscribers() {
            return;
        }
        let Some(sanitized) = sanitize_turn_summary(&summary) else {
            return;
        };
        let stamp = Stamp::new("agent_activity", None);
        let issue = self.ensure_issue(ticket, stamp);
        issue.last_turn_summary = Some(sanitized);
    }

    pub fn observe(&mut self, ticket: &Ticket, observation: ReviewObservation) {
        let Some(pull_url) = public_url(&observation.pull_url) else {
            return;
        };
        let (event, step) = if let Some(ci) = &observation.ci {
            let (label, status) = match ci.status {
                CiStatus::Pending => ("CI observée : en cours", ActivityStatus::Running),
                CiStatus::Success => ("CI observée : réussie", ActivityStatus::Completed),
                CiStatus::Failed => ("CI observée : en échec", ActivityStatus::Failed),
                CiStatus::Unknown => ("CI observée : inconnue", ActivityStatus::Running),
            };
            (
                "ci_observed",
                ActivityStep::new(ActivityKind::Lifecycle, label, Some(status)),
            )
        } else {
            (
                "pull_request_observed",
                ActivityStep::new(
                    ActivityKind::Lifecycle,
                    "PR observée",
                    Some(ActivityStatus::Completed),
                ),
            )
        };
        self.record_with_step(ticket, event, None, false, step);
        let issue = self.issues.get_mut(&ticket.id).expect("recorded issue");
        let previous = issue.review.take();
        let ci = observation
            .ci
            .map(|observation| Ci {
                status: observation.status,
                observed_at: date(observation.observed_at),
                run_url: observation.run_url.as_deref().and_then(public_url),
            })
            .or_else(|| {
                previous
                    .filter(|review| {
                        review.commit == observation.commit && review.pull_url == pull_url
                    })
                    .and_then(|review| review.ci)
            });
        issue.review = Some(Review {
            pull_url,
            commit: observation.commit,
            awaiting_review: observation.awaiting_review,
            ci,
        });
    }

    pub fn retain_recent_and_live(&mut self, is_live: impl Fn(&str) -> bool) {
        self.issues
            .retain(|id, _| self.recent_results.contains(id) || is_live(id));
    }

    pub fn publish(
        &self,
        draining: Option<usize>,
        running: Vec<Active>,
        retrying: Vec<Retry>,
        retryable: HashSet<String>,
        metrics_by_agent: HashMap<AgentKind, Totals>,
        rate_limits: Option<&Map<String, Value>>,
    ) {
        let projection = Projection {
            issues: self.issues.clone(),
            draining,
            running,
            retrying,
            retryable,
            metrics_by_agent,
            rate_limits: rate_limits.and_then(sanitize_rate_limits),
            slots_configured: self.slots_configured,
            workflow_tracker: self.workflow_tracker.clone(),
            workflow_path: self.workflow_path.clone(),
            workflow_agents: self.workflow_agents.clone(),
        };
        self.sender.send_if_modified(|current| {
            if **current == projection {
                return false;
            }
            *current = Arc::new(projection);
            true
        });
    }
}

fn agent_label(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Codex => "Codex",
        AgentKind::Antigravity => "Antigravity",
        AgentKind::Grok => "Grok",
        AgentKind::Claude => "Claude",
        AgentKind::Unknown => "Agent",
    }
}

fn lifecycle_step(event: &'static str, reason: Option<&str>) -> Option<ActivityStep> {
    let (base, status) = match event {
        "attempt_launched" => ("Tentative lancée", ActivityStatus::Running),
        "turn_started" => ("Tour démarré", ActivityStatus::Running),
        "turn_completed" => ("Tour terminé", ActivityStatus::Completed),
        "pull_request_observed" => ("PR observée", ActivityStatus::Completed),
        "ci_observed" => ("CI observée", ActivityStatus::Running),
        "handoff_started" => ("Remise en revue en cours", ActivityStatus::Running),
        "handoff_pending" => ("Remise en revue en attente", ActivityStatus::Running),
        "operator_retry_requested" => ("Relance demandée par l’opérateur", ActivityStatus::Running),
        "retry_scheduled" => ("Relance planifiée", ActivityStatus::Running),
        "retry_withdrawn" => ("Relance annulée", ActivityStatus::Completed),
        "attempt_stalled" => ("Tentative bloquée", ActivityStatus::Failed),
        "published" => ("PR publiée", ActivityStatus::Completed),
        "review_ready" => ("PR prête pour revue", ActivityStatus::Completed),
        "local_handoff" => ("Copie remise à l’opérateur", ActivityStatus::Completed),
        "ci_waiting" => ("Suivi de la CI", ActivityStatus::Running),
        "pr_merge_conflict" => (
            "Conflit de fusion avec la branche de base",
            ActivityStatus::Failed,
        ),
        "completed" => ("Tentative terminée", ActivityStatus::Completed),
        "retryable_failure" => ("Échec avec relance", ActivityStatus::Failed),
        "failed" => ("Échec définitif", ActivityStatus::Failed),
        "agent_quota_exhausted" => ("Quota épuisé", ActivityStatus::Failed),
        "publication_pending" => ("Publication en attente", ActivityStatus::Running),
        "cancelled" => ("Tentative annulée", ActivityStatus::Failed),
        "withdrawn" => ("Ticket retiré", ActivityStatus::Completed),
        "refresh_failed" => ("Lecture du ticket impossible", ActivityStatus::Failed),
        _ => return None,
    };
    let summary = match reason {
        Some(reason) => format!("{base} ({reason})"),
        None => base.to_owned(),
    };
    ActivityStep::new(ActivityKind::Lifecycle, &summary, Some(status))
}

fn is_sensitive_rate_limit_key(key: &str, value: &Value) -> bool {
    let normalized = key.trim().to_ascii_lowercase().replace('-', "_");
    if matches!(
        normalized.as_str(),
        "raw"
            | "header"
            | "headers"
            | "request_headers"
            | "response_headers"
            | "raw_headers"
            | "authorization"
            | "proxy_authorization"
            | "cookie"
            | "set_cookie"
            | "bearer"
            | "pat"
    ) {
        return true;
    }
    if [
        "secret",
        "password",
        "passwd",
        "credential",
        "cookie",
        "private_key",
        "signing_key",
        "api_key",
        "apikey",
        "auth",
    ]
    .iter()
    .any(|needle| normalized.contains(needle))
    {
        return true;
    }
    if normalized.contains("token") {
        match value {
            Value::String(_) => return true,
            Value::Array(items) if items.iter().any(Value::is_string) => return true,
            _ => {}
        }
    }
    false
}

fn sanitize_rate_limit_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && let Ok(mut url) = reqwest::Url::parse(trimmed)
        && matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
    {
        let _ = url.set_username("");
        let _ = url.set_password(None);
        url.set_query(None);
        url.set_fragment(None);
        return url.into();
    }
    redact_secrets(raw)
}

fn sanitize_rate_limit_value(value: &Value) -> Option<Value> {
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                return Some(Value::Object(Map::new()));
            }
            let mut clean = Map::new();
            for (key, item) in map {
                if is_sensitive_rate_limit_key(key, item) {
                    continue;
                }
                if let Some(sanitized) = sanitize_rate_limit_value(item) {
                    clean.insert(key.clone(), sanitized);
                }
            }
            (!clean.is_empty()).then_some(Value::Object(clean))
        }
        Value::Array(items) => Some(Value::Array(
            items.iter().filter_map(sanitize_rate_limit_value).collect(),
        )),
        Value::String(text) => Some(Value::String(sanitize_rate_limit_string(text))),
        Value::Null | Value::Bool(_) | Value::Number(_) => Some(value.clone()),
    }
}

fn sanitize_rate_limits(raw: &Map<String, Value>) -> Option<Map<String, Value>> {
    let mut clean = Map::new();
    for (key, item) in raw {
        if is_sensitive_rate_limit_key(key, item) {
            continue;
        }
        if let Some(sanitized) = sanitize_rate_limit_value(item) {
            clean.insert(key.clone(), sanitized);
        }
    }
    (!clean.is_empty()).then_some(clean)
}

fn public_url(raw: &str) -> Option<String> {
    let mut url = reqwest::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    url.set_query(None);
    url.set_fragment(None);
    Some(url.into())
}

fn persisted_url(raw: &str) -> Option<String> {
    let url = public_url(raw)?;
    url.split('/')
        .all(|segment| redact_secrets(segment) == segment)
        .then_some(url)
}

fn persisted_title(title: &str) -> String {
    let title: String = title
        .split_inclusive(char::is_whitespace)
        .map(|part| {
            let url = part.trim_end();
            if url.starts_with("https://") || url.starts_with("http://") {
                let suffix = &part[url.len()..];
                format!(
                    "{}{suffix}",
                    persisted_url(url).as_deref().unwrap_or("[REDACTED]")
                )
            } else {
                part.to_owned()
            }
        })
        .collect();
    redact_secrets(&title)
}

fn persisted_review(mut review: Review) -> Option<Review> {
    if !matches!(review.commit.len(), 40 | 64)
        || !review.commit.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    review.pull_url = persisted_url(&review.pull_url)?;
    if let Some(ci) = &mut review.ci {
        ci.run_url = ci.run_url.as_deref().and_then(persisted_url);
    }
    Some(review)
}

pub(crate) fn date(value: OffsetDateTime) -> String {
    value
        .format(&Rfc3339)
        .expect("UTC timestamp in RFC 3339 range")
}

pub(crate) fn deadline(now: OffsetDateTime, delay: Duration) -> String {
    let latest =
        OffsetDateTime::from_unix_timestamp(253_402_300_799).expect("last RFC 3339 second");
    let at = time::Duration::try_from(delay)
        .ok()
        .and_then(|delay| now.checked_add(delay))
        .unwrap_or(latest);
    date(at.min(latest))
}

impl Active {
    fn row<'a>(&'a self, issue: &'a Issue, now: Instant) -> ActiveRow<'a> {
        ActiveRow {
            issue,
            attempt: self,
            seconds_running: now.saturating_duration_since(self.started).as_secs_f64(),
        }
    }
}

impl Projection {
    fn retry<'a>(&'a self, issue: &'a Issue, retry: &'a Retry, now: Instant) -> RetryRow<'a> {
        RetryRow {
            issue,
            attempt: retry.attempt,
            due_at: &retry.due_at,
            delay_ms: retry.due.saturating_duration_since(now).as_millis() as u64,
            reason: &retry.reason,
            agent_kind: retry.agent_kind,
        }
    }

    fn snapshot(&self) -> serde_json::Value {
        let now = Instant::now();
        let running: Vec<_> = self
            .running
            .iter()
            .filter_map(|row| {
                self.issues
                    .get(&row.issue_id)
                    .map(|issue| row.row(issue, now))
            })
            .collect();
        let retrying: Vec<_> = self
            .retrying
            .iter()
            .filter_map(|row| {
                self.issues
                    .get(&row.issue_id)
                    .map(|issue| self.retry(issue, row, now))
            })
            .collect();
        let mut metrics = self.metrics_by_agent.clone();
        for row in &self.running {
            let total = metrics.entry(row.agent_kind).or_default();
            total.runtime = total
                .runtime
                .saturating_add(now.saturating_duration_since(row.started));
        }
        let global = Totals::sum(&metrics);
        let codex = metrics.get(&AgentKind::Codex).copied().unwrap_or_default();
        let by_agent: BTreeMap<_, _> = metrics
            .into_iter()
            .map(|(agent, totals)| (agent.as_str(), totals.json()))
            .collect();
        json!({
            "generated_at": date(OffsetDateTime::now_utc()),
            "draining": self.draining.is_some(),
            "counts": { "running": running.len(), "retrying": retrying.len() },
            "running": running,
            "retrying": retrying,
            "issues": self.issues.values().collect::<Vec<_>>(),
            "agent_totals": global.json(),
            "metrics_by_agent": by_agent,
            "codex_totals": codex.json(),
            "rate_limits": self.rate_limits,
            "version": env!("MELOETTA_VERSION"),
            "slots": {
                "used": running.len(),
                "configured": self.slots_configured,
            },
            "workflow": workflow_context(self),
        })
    }
}

fn workflow_context(projection: &Projection) -> Value {
    if projection.workflow_tracker.is_empty() && projection.workflow_path.is_empty() {
        return Value::Null;
    }
    json!({
        "tracker": projection.workflow_tracker,
        "path": projection.workflow_path,
        "agents": projection.workflow_agents,
    })
}

/// A reader can clone the current state without waiting for an orchestration tick.
#[derive(Clone)]
pub struct DashboardState {
    projection: watch::Receiver<Arc<Projection>>,
    commands: Option<mpsc::Sender<OperatorCommand>>,
    drain: Option<DrainHandle>,
    refresh_pending: Arc<AtomicBool>,
}

impl DashboardState {
    pub fn router(self) -> Router {
        self.api_router()
            .route("/", get(index))
            .route("/assets/{name}", get(asset))
    }

    fn api_router(self) -> Router {
        Router::new()
            .route("/api/v1/state", get(state))
            .route("/api/v1/events", get(events))
            .route(
                "/api/v1/refresh",
                post(refresh).fallback(operator_method_not_allowed),
            )
            .route(
                "/api/v1/drain",
                post(drain).fallback(operator_method_not_allowed),
            )
            .route("/api/v1/{identifier}", get(issue))
            .route("/api/v1/{identifier}/retry", post(retry_issue))
            .with_state(self)
    }
}

pub struct WorkflowSurface {
    pub path: PathBuf,
    pub tracker: String,
    pub agents: Vec<String>,
    pub slots_configured: u64,
    pub instance_slots: u64,
    pub dashboard: DashboardState,
}

#[derive(Clone)]
struct CatalogSource {
    rank: usize,
    prefix: String,
    tracker: String,
    path: String,
    agents: Vec<String>,
    slots_configured: u64,
    state: DashboardState,
}

pub fn workflows_router(workflows: impl IntoIterator<Item = WorkflowSurface>) -> Router {
    let mut router = Router::new()
        .route("/assets/{name}", get(asset))
        .route("/", get(index));
    let mut sources = Vec::new();
    let mut instance_slots = 0u64;
    for (position, surface) in workflows.into_iter().enumerate() {
        if position == 0 {
            instance_slots = surface.instance_slots;
        }
        let rank = position + 1;
        let prefix = format!("/workflows/{rank}");
        sources.push(CatalogSource {
            rank,
            prefix: format!("{prefix}/"),
            tracker: surface.tracker,
            path: surface.path.display().to_string(),
            agents: surface.agents,
            slots_configured: surface.slots_configured,
            state: surface.dashboard.clone(),
        });
        router = router
            .route(&format!("{prefix}/"), get(index))
            .nest(&prefix, surface.dashboard.api_router());
    }
    router.route(
        "/api/v1/workflows",
        get(move || {
            let sources = sources.clone();
            async move { no_store(Json(catalog_body(&sources, instance_slots))) }
        }),
    )
}

fn catalog_body(sources: &[CatalogSource], instance_slots: u64) -> Value {
    let mut used = 0u64;
    let mut draining = false;
    let mut workflows = Vec::with_capacity(sources.len());
    for source in sources {
        let projection = source.state.projection.borrow();
        let mut snapshot = projection.snapshot();
        // A live attempt supersedes its previous result in all hub indicators.
        let live: HashSet<_> = projection
            .running
            .iter()
            .map(|row| row.issue_id.as_str())
            .chain(projection.retrying.iter().map(|row| row.issue_id.as_str()))
            .collect();
        if let Some(issues) = snapshot["issues"].as_array_mut() {
            issues.retain(|issue| {
                issue["issue_id"]
                    .as_str()
                    .is_none_or(|id| !live.contains(id))
            });
        }
        let running = snapshot["counts"]["running"].as_u64().unwrap_or(0);
        let retrying = snapshot["counts"]["retrying"].as_u64().unwrap_or(0);
        let (ready, failed) = result_counts(&snapshot);
        let row_draining = snapshot["draining"].as_bool().unwrap_or(false);
        draining |= row_draining;
        used = used.saturating_add(running);
        workflows.push(json!({
            "rank": source.rank,
            "prefix": source.prefix,
            "tracker": source.tracker,
            "workflow_path": source.path,
            "agents": source.agents,
            "counts": {
                "running": running,
                "retrying": retrying,
                "ready": ready,
                "failed": failed,
            },
            "slots": { "used": running, "configured": source.slots_configured },
            "tokens": snapshot.get("agent_totals").cloned().unwrap_or_else(|| json!({
                "input_tokens": 0,
                "output_tokens": 0,
                "total_tokens": 0,
                "seconds_running": 0.0
            })),
            "activity": activity_line(&snapshot),
            "next_retry_at": earliest_retry(&snapshot),
            "ci_ok": ci_ok_count(&snapshot),
            "failed_identifier": failed_identifier(&snapshot),
            "draining": row_draining,
        }));
    }
    json!({
        "version": env!("MELOETTA_VERSION"),
        "draining": draining,
        "slots": { "used": used, "configured": instance_slots },
        "workflows": workflows,
    })
}

fn result_counts(snapshot: &Value) -> (u64, u64) {
    let mut ready = 0;
    let mut failed = 0;
    let Some(issues) = snapshot.get("issues").and_then(Value::as_array) else {
        return (0, 0);
    };
    for issue in issues {
        match issue.pointer("/last_result/event").and_then(Value::as_str) {
            Some("review_ready") => ready += 1,
            Some("failed") => failed += 1,
            _ => {}
        }
    }
    (ready, failed)
}

fn earliest_retry(snapshot: &Value) -> Option<String> {
    snapshot
        .get("retrying")?
        .as_array()?
        .iter()
        .filter_map(|row| row.get("due_at").and_then(Value::as_str))
        .min()
        .map(str::to_owned)
}

fn ci_ok_count(snapshot: &Value) -> u64 {
    snapshot
        .get("issues")
        .and_then(Value::as_array)
        .map(|issues| {
            issues
                .iter()
                .filter(|issue| {
                    issue.pointer("/last_result/event").and_then(Value::as_str)
                        == Some("review_ready")
                        && issue.pointer("/review/ci/status").and_then(Value::as_str)
                            == Some("success")
                })
                .count() as u64
        })
        .unwrap_or(0)
}

fn failed_identifier(snapshot: &Value) -> Option<String> {
    snapshot
        .get("issues")?
        .as_array()?
        .iter()
        .find(|issue| issue.pointer("/last_result/event").and_then(Value::as_str) == Some("failed"))
        .and_then(|issue| issue.get("issue_identifier").and_then(Value::as_str))
        .map(str::to_owned)
}

fn activity_line(snapshot: &Value) -> Option<String> {
    let mut activities = Vec::new();
    if let Some(rows) = snapshot.get("running").and_then(Value::as_array) {
        for row in rows {
            let Some(summary) = row
                .pointer("/current_activity/summary")
                .and_then(Value::as_str)
            else {
                continue;
            };
            let at = row
                .pointer("/current_activity/at")
                .and_then(Value::as_str)
                .unwrap_or("");
            let identifier = row
                .get("issue_identifier")
                .and_then(Value::as_str)
                .unwrap_or("");
            let kind = row
                .pointer("/current_activity/kind")
                .and_then(Value::as_str)
                .unwrap_or("");
            let prefix = match kind {
                "command" => "$ ",
                "tool" => "> ",
                _ => "",
            };
            let body = format!("{prefix}{summary}");
            let line = if identifier.is_empty() {
                body
            } else if body.is_empty() {
                identifier.to_owned()
            } else {
                format!("{identifier} {body}")
            };
            activities.push((at, line));
        }
    }
    activities.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    if !activities.is_empty() {
        let lines: Vec<_> = activities
            .into_iter()
            .take(2)
            .map(|(_, line)| line)
            .collect();
        return Some(lines.join(" · "));
    }
    let retry = snapshot
        .get("retrying")
        .and_then(Value::as_array)
        .and_then(|rows| rows.first())?;
    let identifier = retry.get("issue_identifier").and_then(Value::as_str)?;
    let reason = retry.get("reason").and_then(Value::as_str).unwrap_or("");
    Some(format!("{identifier} · relance · {reason}"))
}

pub async fn bind(port: Option<u16>) -> io::Result<Option<TcpListener>> {
    match port {
        Some(port) => TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .await
            .map(Some),
        None => Ok(None),
    }
}

async fn state(State(state): State<DashboardState>) -> impl IntoResponse {
    let projection = state.projection.borrow().clone();
    no_store(Json(projection.snapshot()))
}

async fn issue(
    State(state): State<DashboardState>,
    Path(identifier): Path<String>,
) -> impl IntoResponse {
    let projection = state.projection.borrow().clone();
    let Some(issue) = projection
        .issues
        .values()
        .find(|issue| issue.issue_identifier == identifier)
    else {
        return error_response(StatusCode::NOT_FOUND, "issue_not_found", "Issue not found");
    };
    let git = match &issue.workspace {
        Some(workspaces) => {
            workspaces
                .git_overview(&issue.issue_id, &issue.issue_identifier)
                .await
        }
        None => None,
    };
    let now = Instant::now();
    let running = projection
        .running
        .iter()
        .find(|row| row.issue_id == issue.issue_id)
        .map(|row| row.row(issue, now));
    let retry = projection
        .retrying
        .iter()
        .find(|row| row.issue_id == issue.issue_id)
        .map(|row| projection.retry(issue, row, now));
    let retryable = running.is_none() && projection.retryable.contains(&issue.issue_id);
    no_store(Json(IssueDetail {
        issue,
        running,
        retry,
        retryable,
        activity: issue.activity.iter().collect(),
        last_turn_summary: issue.last_turn_summary.as_deref(),
        last_error: issue.last_error.as_deref(),
        git,
    }))
    .into_response()
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RetryRequest {
    #[serde(default = "default_true")]
    clear_local_handoff: bool,
}

fn single_header<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Result<Option<&'a str>, ()> {
    let mut values = headers.get_all(name).iter();
    let Some(first) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(());
    }
    first.to_str().map(Some).map_err(|_| ())
}

fn parse_local_authority(host: &str) -> Option<(String, Option<u16>)> {
    let host = host.trim();
    if host.is_empty()
        || host
            .bytes()
            .any(|b| b.is_ascii_whitespace() || matches!(b, b'/' | b'?' | b'#' | b'@'))
    {
        return None;
    }
    let url = reqwest::Url::parse(&format!("http://{host}")).ok()?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let hostname = url.host_str()?;
    if !matches!(hostname, "127.0.0.1" | "localhost") {
        return None;
    }
    Some((hostname.to_owned(), url.port_or_known_default()))
}

fn verify_same_origin(headers: &HeaderMap) -> bool {
    let Ok(host_header) = single_header(headers, &header::HOST) else {
        return false;
    };
    let host_authority = match host_header {
        Some(host) => match parse_local_authority(host) {
            Some(authority) => Some(authority),
            None => return false,
        },
        None => None,
    };

    let Ok(sec_fetch_site) = single_header(headers, &SEC_FETCH_SITE) else {
        return false;
    };
    if let Some(site) = sec_fetch_site
        && !matches!(site.trim(), "same-origin" | "none")
    {
        return false;
    }

    let Ok(origin_header) = single_header(headers, &header::ORIGIN) else {
        return false;
    };
    if let Some(raw_origin) = origin_header {
        let trimmed = raw_origin.trim();
        if trimmed.ends_with('/') {
            return false;
        }
        let Ok(origin) = reqwest::Url::parse(trimmed) else {
            return false;
        };
        if origin.scheme() != "http"
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
        {
            return false;
        }
        let Some(hostname) = origin.host_str() else {
            return false;
        };
        if !matches!(hostname, "127.0.0.1" | "localhost") {
            return false;
        }
        if let Some((ref expected_host, expected_port)) = host_authority
            && (hostname != expected_host || origin.port_or_known_default() != expected_port)
        {
            return false;
        }
        return true;
    }

    let Ok(referer_header) = single_header(headers, &header::REFERER) else {
        return false;
    };
    if let Some(raw_referer) = referer_header {
        let Ok(referer) = reqwest::Url::parse(raw_referer.trim()) else {
            return false;
        };
        if referer.scheme() != "http"
            || !referer.username().is_empty()
            || referer.password().is_some()
        {
            return false;
        }
        let Some(hostname) = referer.host_str() else {
            return false;
        };
        if !matches!(hostname, "127.0.0.1" | "localhost") {
            return false;
        }
        if let Some((ref expected_host, expected_port)) = host_authority
            && (hostname != expected_host || referer.port_or_known_default() != expected_port)
        {
            return false;
        }
    }

    true
}

fn error_response(status: StatusCode, code: &'static str, message: &str) -> Response {
    no_store((
        status,
        Json(json!({ "error": { "code": code, "message": message } })),
    ))
    .into_response()
}

async fn operator_method_not_allowed() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST"), (header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "error": {
                "code": "method_not_allowed",
                "message": "Method not allowed",
            }
        })),
    )
        .into_response()
}

async fn empty_operator_body(body: Body) -> bool {
    let Ok(bytes) = to_bytes(body, MAX_OPERATOR_BODY_BYTES).await else {
        return false;
    };
    bytes.iter().all(|b| b.is_ascii_whitespace())
        || matches!(serde_json::from_slice::<Value>(&bytes), Ok(Value::Object(map)) if map.is_empty())
}

fn orchestrator_unavailable() -> Response {
    error_response(
        StatusCode::SERVICE_UNAVAILABLE,
        "orchestrator_unavailable",
        "Orchestrator is unavailable",
    )
}

async fn drain(
    State(mut state): State<DashboardState>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !verify_same_origin(&headers) {
        return error_response(
            StatusCode::FORBIDDEN,
            "forbidden_origin",
            "Cross-origin drain requests are forbidden",
        );
    }
    if !empty_operator_body(body).await {
        return error_response(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Invalid drain request body",
        );
    }
    let Some(drain) = state.drain.as_ref() else {
        return orchestrator_unavailable();
    };
    drain.request();
    let Ok(projection) = state
        .projection
        .wait_for(|state| state.draining.is_some())
        .await
    else {
        return orchestrator_unavailable();
    };
    no_store((
        StatusCode::ACCEPTED,
        Json(json!({
            "draining": true,
            "active_attempts": projection.draining.expect("confirmed drain"),
        })),
    ))
    .into_response()
}

async fn refresh(State(state): State<DashboardState>, headers: HeaderMap, body: Body) -> Response {
    if !verify_same_origin(&headers) {
        return error_response(
            StatusCode::FORBIDDEN,
            "forbidden_origin",
            "Cross-origin refresh requests are forbidden",
        );
    }
    if !empty_operator_body(body).await {
        return error_response(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Invalid refresh request body",
        );
    }
    let Some(commands) = state.commands.as_ref() else {
        return orchestrator_unavailable();
    };
    if commands.is_closed() {
        return orchestrator_unavailable();
    }
    let coalesced = state.refresh_pending.swap(true, Ordering::AcqRel);
    if !coalesced {
        let guard = RefreshGuard {
            pending: Arc::clone(&state.refresh_pending),
        };
        if commands
            .send(OperatorCommand::Refresh(guard))
            .await
            .is_err()
        {
            return orchestrator_unavailable();
        }
    } else if commands.is_closed() {
        return orchestrator_unavailable();
    }
    no_store((
        StatusCode::ACCEPTED,
        Json(json!({
            "queued": true,
            "coalesced": coalesced,
            "requested_at": date(OffsetDateTime::now_utc()),
            "operations": ["poll", "reconcile"],
        })),
    ))
    .into_response()
}

async fn retry_issue(
    State(state): State<DashboardState>,
    Path(identifier): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !verify_same_origin(&headers) {
        return error_response(
            StatusCode::FORBIDDEN,
            "forbidden_origin",
            "Cross-origin retry requests are forbidden",
        );
    }
    let bytes = match to_bytes(body, MAX_OPERATOR_BODY_BYTES).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "Invalid retry request body",
            );
        }
    };
    let clear_local_handoff = if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        true
    } else {
        match serde_json::from_slice::<RetryRequest>(&bytes) {
            Ok(parsed) => parsed.clear_local_handoff,
            Err(_) => {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "Invalid retry request body",
                );
            }
        }
    };
    let Some(commands) = state.commands.as_ref() else {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "orchestrator_unavailable",
            "Orchestrator is unavailable",
        );
    };
    let (reply_tx, reply_rx) = oneshot::channel();
    if commands
        .send(OperatorCommand::Retry {
            identifier,
            clear_local_handoff,
            reply: reply_tx,
        })
        .await
        .is_err()
    {
        return error_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "orchestrator_unavailable",
            "Orchestrator is unavailable",
        );
    }
    let result = match reply_rx.await {
        Ok(result) => result,
        Err(_) => {
            return error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "orchestrator_unavailable",
                "Orchestrator is unavailable",
            );
        }
    };
    match result {
        RetryCommandResult::Accepted {
            issue_id,
            issue_identifier,
            previous_state,
            cleared_local_handoff,
        } => no_store((
            StatusCode::ACCEPTED,
            Json(json!({
                "queued": true,
                "issue_id": issue_id,
                "issue_identifier": issue_identifier,
                "previous_state": previous_state,
                "cleared_local_handoff": cleared_local_handoff,
                "requested_at": date(OffsetDateTime::now_utc()),
            })),
        ))
        .into_response(),
        RetryCommandResult::NotFound => {
            error_response(StatusCode::NOT_FOUND, "issue_not_found", "Issue not found")
        }
        RetryCommandResult::AlreadyRunning => error_response(
            StatusCode::CONFLICT,
            "issue_already_running",
            "Issue already has an active attempt",
        ),
        RetryCommandResult::NotRetryable => error_response(
            StatusCode::CONFLICT,
            "issue_not_retryable",
            "Issue is not in a retryable state",
        ),
        RetryCommandResult::Failed(message) => {
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "retry_failed", &message)
        }
    }
}

async fn events(State(state): State<DashboardState>) -> impl IntoResponse {
    let stream = futures_util::stream::unfold(
        (state.projection, true),
        |(mut receiver, initial)| async move {
            if !initial {
                receiver.changed().await.ok()?;
            }
            let projection = receiver.borrow_and_update().clone();
            let event = Event::default()
                .event("state")
                .json_data(projection.snapshot())
                .expect("snapshot is serializable");
            Some((Ok::<_, Infallible>(event), (receiver, false)))
        },
    );
    no_store(Sse::new(stream).keep_alive(KeepAlive::default()))
}

fn no_store(body: impl IntoResponse) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], body)
}

include!(concat!(env!("OUT_DIR"), "/dashboard_assets.rs"));

async fn index() -> Response {
    serve_asset("index.html")
}

async fn asset(Path(name): Path<String>) -> Response {
    serve_asset(&format!("assets/{name}"))
}

fn serve_asset(path: &str) -> Response {
    if let Some((_, content_type, body)) = ASSETS.iter().find(|(name, _, _)| *name == path) {
        return no_store(([(header::CONTENT_TYPE, *content_type)], *body)).into_response();
    }
    if path == "index.html" {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Build the dashboard with npm --prefix dashboard run build and rebuild Meloetta.",
        )
            .into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use futures_util::{Stream, StreamExt};
    use tower::ServiceExt;

    #[test]
    fn hub_shows_the_two_latest_active_tickets_before_retries() {
        let snapshot = json!({
            "running": [
                {"issue_identifier":"GH-1","current_activity":{"at":"10:01","kind":"tool","summary":"publish"}},
                {"issue_identifier":"GH-2","current_activity":{"at":"10:00","summary":"older"}},
                {"issue_identifier":"GH-3","current_activity":{"at":"10:02","kind":"command","summary":"cargo test"}}
            ],
            "retrying": [{"issue_identifier":"GH-4","reason":"quota"}]
        });
        assert_eq!(
            activity_line(&snapshot).as_deref(),
            Some("GH-3 $ cargo test · GH-1 > publish")
        );
    }

    #[tokio::test]
    async fn workflow_routes_distinguish_tickets_with_the_same_number() {
        let view = |name, event: &'static str| {
            let (mut dashboard, state) = Dashboard::new();
            let ticket = Ticket {
                id: "1".into(),
                identifier: "GH-1".into(),
                title: format!("Ticket {name}"),
                ..Ticket::default()
            };
            dashboard.record(&ticket, event, None, true);
            // GH-1 is running again. Only GH-2 still needs attention.
            dashboard.record(
                &Ticket {
                    id: "2".into(),
                    identifier: "GH-2".into(),
                    ..Ticket::default()
                },
                event,
                None,
                true,
            );
            if name == "first" {
                dashboard.record_activity(
                    &ticket,
                    ActivityStep::new(
                        ActivityKind::Command,
                        "cargo test ghp_catalogsecretvalue",
                        None,
                    )
                    .unwrap(),
                );
            }
            let mut limits = Map::new();
            limits.insert(
                "token".into(),
                Value::String("ghp_catalogsecretvalue".into()),
            );
            limits.insert("remaining".into(), json!(7));
            dashboard.publish(
                None,
                vec![Active {
                    issue_id: "1".into(),
                    state: "open".into(),
                    session_id: None,
                    agent_kind: AgentKind::Codex,
                    resumed_from: None,
                    resume_reason: None,
                    quota_retry_at: None,
                    attempt: 1,
                    turn_count: 1,
                    max_turns: 5,
                    started_at: date(OffsetDateTime::now_utc()),
                    tokens: None,
                    phase: "running",
                    started: Instant::now(),
                }],
                vec![],
                HashSet::new(),
                HashMap::new(),
                Some(&limits),
            );
            WorkflowSurface {
                path: PathBuf::from(format!("{name}/<WORKFLOW>.md")),
                tracker: format!("test/{name}"),
                agents: vec!["codex".into(), "claude".into()],
                slots_configured: 2,
                instance_slots: 3,
                dashboard: state,
            }
        };
        let router = workflows_router([view("first", "review_ready"), view("second", "failed")]);
        let catalog = get(&router, "/api/v1/workflows").await;
        assert_eq!(catalog.status(), StatusCode::OK);
        assert_eq!(catalog.headers()[header::CONTENT_TYPE], "application/json");
        let bytes = to_bytes(catalog.into_body(), 64 * 1024).await.unwrap();
        let body = std::str::from_utf8(&bytes).unwrap();
        assert!(!body.contains("ghp_catalogsecretvalue"));
        assert!(!body.contains("rate_limits"));
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["slots"]["configured"], 3);
        assert_eq!(json["slots"]["used"], 2);
        assert_eq!(json["workflows"][0]["rank"], 1);
        assert_eq!(json["workflows"][0]["prefix"], "/workflows/1/");
        assert_eq!(json["workflows"][0]["tracker"], "test/first");
        assert_eq!(json["workflows"][0]["workflow_path"], "first/<WORKFLOW>.md");
        assert_eq!(json["workflows"][0]["agents"], json!(["codex", "claude"]));
        assert_eq!(json["workflows"][0]["counts"]["ready"], 1);
        assert_eq!(json["workflows"][0]["counts"]["failed"], 0);
        assert_eq!(json["workflows"][0]["counts"]["running"], 1);
        assert_eq!(json["workflows"][0]["slots"]["configured"], 2);
        assert!(
            json["workflows"][0]["activity"]
                .as_str()
                .unwrap()
                .contains("GH-1 $ cargo test")
        );
        assert_eq!(json["workflows"][1]["prefix"], "/workflows/2/");
        assert_eq!(json["workflows"][1]["counts"]["failed"], 1);
        assert_eq!(json["workflows"][1]["counts"]["ready"], 0);
        assert!(json["workflows"][0]["next_retry_at"].is_null());
        assert_eq!(json["workflows"][0]["ci_ok"], 0);
        assert!(json["workflows"][0]["failed_identifier"].is_null());
        assert_eq!(json["workflows"][1]["failed_identifier"], "GH-2");
        assert_eq!(json["workflows"][1]["ci_ok"], 0);

        let root = get(&router, "/").await;
        let nested = get(&router, "/workflows/1/").await;
        assert_eq!(root.status(), nested.status());
        assert_eq!(
            root.headers()[header::CONTENT_TYPE],
            nested.headers()[header::CONTENT_TYPE]
        );
        if !ASSETS.is_empty() {
            assert_eq!(root.status(), StatusCode::OK);
            let html = std::str::from_utf8(&to_bytes(root.into_body(), 64 * 1024).await.unwrap())
                .unwrap()
                .to_owned();
            assert!(html.contains("id=\"app\""));
            assert!(!html.contains("<h1>Workflows Meloetta</h1>"));
        }

        let mono = Dashboard::new().1.router();
        let missing = get(&mono, "/api/v1/workflows").await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let missing_body = to_bytes(missing.into_body(), 4096).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&missing_body).unwrap()["error"]["code"],
            "issue_not_found"
        );

        for (position, name) in [(1, "first"), (2, "second")] {
            let detail = get(&router, &format!("/workflows/{position}/api/v1/GH-1")).await;
            assert_eq!(detail.status(), StatusCode::OK);
            let bytes = to_bytes(detail.into_body(), 4096).await.unwrap();
            let json: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(json["issue_title"], format!("Ticket {name}"));
        }
    }

    #[test]
    fn observability_history_keeps_the_latest_result_per_ticket() {
        let (mut dashboard, _state) = Dashboard::new();
        let make_ticket = |id| Ticket {
            id: format!("ticket-{id}"),
            identifier: format!("GH-{id}"),
            ..Ticket::default()
        };
        for id in 0..55 {
            dashboard.record(&make_ticket(id), "completed", None, true);
        }
        let ticket = make_ticket(0);
        dashboard.record(&ticket, "failed", Some("private-reason"), true);
        dashboard.record_activity(
            &ticket,
            ActivityStep::new(ActivityKind::Command, "private-command", None).unwrap(),
        );
        dashboard.record_turn_summary(&ticket, "private-summary".into());
        dashboard.record(&make_ticket(99), "attempt_launched", None, false);

        dashboard.retain_recent_and_live(|id| id == "ticket-99");
        assert!(dashboard.has_identifier("GH-99"));
        assert!(!dashboard.has_identifier("GH-5"));
        assert!(dashboard.has_identifier("GH-6"));

        let encoded = serde_json::to_string(&dashboard.recent_results()).unwrap();
        assert!(!encoded.contains("private-"));
        let recent: Vec<SavedIssue> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(recent.len(), 50);
        assert_eq!(recent[0].issue_id, "ticket-0");
        assert_eq!(recent[0].last_result.event, "failed");
        assert_eq!(recent[0].last_event.event, "agent_activity");
        assert_eq!(recent[1].issue_id, "ticket-54");
        assert_eq!(recent[49].issue_id, "ticket-6");

        let mut oversized: Vec<SavedIssue> = serde_json::from_str(&encoded).unwrap();
        oversized.insert(
            0,
            serde_json::from_value(serde_json::to_value(&recent[0]).unwrap()).unwrap(),
        );
        oversized.extend(recent);
        let mut restored = Dashboard::projection();
        restored.restore_results(oversized);
        assert_eq!(restored.issues.len(), 50);
        assert!(restored.issues["ticket-0"].activity.is_empty());
        assert_eq!(
            serde_json::to_string(&restored.recent_results()).unwrap(),
            encoded
        );
    }

    async fn get(router: &Router, path: &str) -> Response {
        router
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    async fn next_state<E: std::fmt::Debug>(
        stream: &mut (impl Stream<Item = Result<axum::body::Bytes, E>> + Unpin),
    ) -> serde_json::Value {
        let chunk = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let data = std::str::from_utf8(&chunk).unwrap();
        assert!(data.starts_with("event: state\n"), "{data}");
        serde_json::from_str(
            data.lines()
                .find_map(|line| line.strip_prefix("data: "))
                .unwrap(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn reconnect_and_lagged_client_receive_the_latest_state() {
        let (mut dashboard, state) = Dashboard::new();
        let router = state.router();
        let response = get(&router, "/api/v1/events").await;
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/event-stream"
        );
        let mut slow = response.into_body().into_data_stream();
        assert_eq!(next_state(&mut slow).await["issues"], json!([]));
        let mut disconnected = get(&router, "/api/v1/events")
            .await
            .into_body()
            .into_data_stream();
        assert_eq!(next_state(&mut disconnected).await["issues"], json!([]));
        drop(disconnected);

        let ticket = Ticket {
            id: "1".into(),
            identifier: "GH-1".into(),
            ..Ticket::default()
        };
        for event in ["attempt_launched", "turn_completed", "failed"] {
            dashboard.record(&ticket, event, None, true);
            dashboard.publish(None, vec![], vec![], HashSet::new(), HashMap::new(), None);
        }
        let mut reconnect = get(&router, "/api/v1/events")
            .await
            .into_body()
            .into_data_stream();
        for stream in [&mut slow, &mut reconnect] {
            assert_eq!(
                next_state(stream).await["issues"][0]["last_event"]["event"],
                "failed"
            );
        }
    }

    #[tokio::test]
    async fn detail_keeps_the_error_until_the_next_result() {
        let (mut dashboard, state) = Dashboard::new();
        let router = state.router();
        let ticket = Ticket {
            id: "1".into(),
            identifier: "GH-1".into(),
            ..Ticket::default()
        };
        dashboard.record_result(
            &ticket,
            "retryable_failure",
            Some("agent_turn_failed"),
            Some("Commande refusée [REDACTED]"),
            AgentKind::Codex,
            Duration::from_secs(42),
        );
        dashboard.record(&ticket, "retry_scheduled", None, false);
        dashboard.publish(None, vec![], vec![], HashSet::new(), HashMap::new(), None);
        let response = get(&router, "/api/v1/GH-1").await;
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        let detail: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(detail["last_attempt"]["agent_kind"], "codex");
        assert_eq!(detail["last_attempt"]["seconds_running"], 42.0);
        assert_eq!(detail["last_error"], "Commande refusée [REDACTED]");

        dashboard.record(&ticket, "completed", None, true);
        dashboard.publish(None, vec![], vec![], HashSet::new(), HashMap::new(), None);
        let response = get(&router, "/api/v1/GH-1").await;
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        let detail: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(detail.get("last_error"), Some(&Value::Null));
    }

    #[tokio::test]
    async fn detail_returns_a_json_404_for_an_unknown_ticket() {
        let (_dashboard, state) = Dashboard::new();
        let router = state.router();
        let response = get(&router, "/api/v1/GH-404").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["error"]["code"],
            "issue_not_found"
        );
    }

    #[tokio::test]
    async fn built_dashboard_and_assets_are_served_on_the_api_origin() {
        let (_dashboard, state) = Dashboard::new();
        let router = state.router();
        assert!(
            !ASSETS.is_empty(),
            "dashboard assets are empty; run `npm --prefix dashboard run build` before cargo test"
        );
        let response = get(&router, "/").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        let html = std::str::from_utf8(&body).unwrap();
        for extension in [".js", ".css"] {
            assert!(ASSETS.iter().any(|(path, _, _)| {
                path.ends_with(extension) && html.contains(&format!("/{path}"))
            }));
        }
        for (path, content_type, _) in ASSETS
            .iter()
            .filter(|(path, _, _)| path.starts_with("assets/"))
        {
            let response = get(&router, &format!("/{path}")).await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()[header::CONTENT_TYPE], *content_type);
        }
    }

    #[tokio::test]
    async fn activity_ring_buffer_is_bounded_deduplicated_and_exposed_with_title_and_summary() {
        let (mut dashboard, state) = Dashboard::new();
        let router = state.router();
        let ticket = Ticket {
            id: "40".into(),
            identifier: "GH-40".into(),
            title: "Fil d'activité en direct".into(),
            url: Some("https://github.com/monzey/meloetta/issues/40?token=secret#top".into()),
            ..Ticket::default()
        };

        for idx in 1..=(MAX_ACTIVITY_STEPS + 20) {
            let step = ActivityStep::new(
                ActivityKind::Command,
                &format!("cargo test step-{idx}"),
                Some(ActivityStatus::Running),
            )
            .unwrap();
            dashboard.record_activity(&ticket, step);
        }
        // Consecutive duplicate step updates timestamp without growing buffer
        let dup = ActivityStep::new(
            ActivityKind::Command,
            &format!("cargo test step-{}", MAX_ACTIVITY_STEPS + 20),
            Some(ActivityStatus::Running),
        )
        .unwrap();
        dashboard.record_activity(&ticket, dup);
        // Metrics update must NOT overwrite current_activity
        dashboard.record(&ticket, "metrics_updated", None, false);
        dashboard.record_turn_summary(
            &ticket,
            format!(
                "Résumé final TOKEN=ghp_1234567890abcdef {}",
                "x".repeat(2500)
            ),
        );
        dashboard.publish(None, vec![], vec![], HashSet::new(), HashMap::new(), None);

        let state_body = to_bytes(get(&router, "/api/v1/state").await.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let state_json: serde_json::Value = serde_json::from_slice(&state_body).unwrap();
        assert_eq!(
            state_json["issues"][0]["issue_title"],
            "Fil d'activité en direct"
        );
        assert_eq!(
            state_json["issues"][0]["issue_url"],
            "https://github.com/monzey/meloetta/issues/40"
        );
        assert_eq!(
            state_json["issues"][0]["current_activity"]["summary"],
            format!("cargo test step-{}", MAX_ACTIVITY_STEPS + 20)
        );
        assert!(state_json["issues"][0].get("activity").is_none());
        assert!(state_json["issues"][0].get("last_turn_summary").is_none());

        let detail_body = to_bytes(get(&router, "/api/v1/GH-40").await.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let detail: serde_json::Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail["issue_title"], "Fil d'activité en direct");
        assert_eq!(detail["git"], serde_json::Value::Null);
        let timeline = detail["activity"].as_array().unwrap();
        assert_eq!(timeline.len(), MAX_ACTIVITY_STEPS);
        assert_eq!(timeline[0]["summary"], "cargo test step-21");
        assert_eq!(
            timeline[MAX_ACTIVITY_STEPS - 1]["summary"],
            format!("cargo test step-{}", MAX_ACTIVITY_STEPS + 20)
        );
        let summary = detail["last_turn_summary"].as_str().unwrap();
        assert_eq!(
            summary.chars().count(),
            crate::agent::MAX_TURN_SUMMARY_CHARS
        );
        assert!(!summary.contains("ghp_1234567890abcdef"));
        assert!(summary.contains("TOKEN=[REDACTED]"));
        assert!(!detail.to_string().contains("token=secret"));
        assert_eq!(detail["retryable"], false);
    }

    #[test]
    fn activity_timeline_merges_status_thinking_and_identical_messages() {
        let step = |kind, summary: &str, status| {
            ActivityStep::new(kind, summary, status).expect("summary")
        };
        let running = Some(ActivityStatus::Running);
        let completed = Some(ActivityStatus::Completed);
        let failed = Some(ActivityStatus::Failed);

        let merged = fold_activity([
            step(ActivityKind::Command, "cargo test", running),
            step(ActivityKind::Command, "cargo test", completed),
            step(ActivityKind::File, "src/lib.rs", running),
            step(ActivityKind::File, "src/lib.rs", failed),
            step(ActivityKind::Tool, "search", running),
            step(ActivityKind::Tool, "search", completed),
        ]);
        assert_eq!(
            merged
                .iter()
                .map(|step| (step.kind, step.summary.as_str(), step.status))
                .collect::<Vec<_>>(),
            vec![
                (ActivityKind::Command, "cargo test", completed),
                (ActivityKind::File, "src/lib.rs", failed),
                (ActivityKind::Tool, "search", completed),
            ]
        );

        let separate = fold_activity([
            step(ActivityKind::Command, "cargo test", running),
            step(ActivityKind::File, "src/lib.rs", running),
            step(ActivityKind::Command, "cargo test", completed),
            step(ActivityKind::Tool, "search", running),
            step(ActivityKind::Tool, "autre", completed),
        ]);
        assert_eq!(separate.len(), 5);

        let thoughts = fold_activity([
            step(ActivityKind::Thinking, "Suite", running),
            step(ActivityKind::Thinking, "Suite du raisonnement", running),
            step(ActivityKind::Thinking, "Suite du raisonnement", completed),
            step(ActivityKind::Thinking, "Autre piste", completed),
        ]);
        assert_eq!(
            thoughts
                .iter()
                .map(|step| (step.summary.as_str(), step.status))
                .collect::<Vec<_>>(),
            vec![
                ("Suite du raisonnement", completed),
                ("Autre piste", completed),
            ]
        );

        let messages = fold_activity([
            step(ActivityKind::Message, "Bilan.", None),
            step(ActivityKind::Message, "Bilan.", completed),
            step(ActivityKind::Message, "Bilan.", completed),
            step(ActivityKind::Message, "Autre bilan.", completed),
        ]);
        assert_eq!(
            messages
                .iter()
                .map(|step| (step.summary.as_str(), step.status))
                .collect::<Vec<_>>(),
            vec![("Bilan.", completed), ("Autre bilan.", completed)]
        );

        let mut bounded = Vec::new();
        for idx in 1..=MAX_ACTIVITY_STEPS {
            bounded.push(step(ActivityKind::Command, &format!("cmd {idx}"), running));
        }
        bounded.push(step(
            ActivityKind::Command,
            &format!("cmd {MAX_ACTIVITY_STEPS}"),
            completed,
        ));
        let timeline = fold_activity(bounded);
        assert_eq!(timeline.len(), MAX_ACTIVITY_STEPS);
        assert_eq!(timeline[0].summary, "cmd 1");
        assert_eq!(timeline[MAX_ACTIVITY_STEPS - 1].summary, "cmd 50");
        assert_eq!(
            timeline[MAX_ACTIVITY_STEPS - 1].status,
            Some(ActivityStatus::Completed)
        );
    }

    #[tokio::test]
    async fn retry_endpoint_validates_same_origin_methods_and_status_codes() {
        let (tx, mut rx) = mpsc::channel(8);
        let (mut dashboard, state) = Dashboard::with_commands(Some(tx));
        let router = state.router();
        let ticket = Ticket {
            id: "69".into(),
            identifier: "GH-69".into(),
            title: "Relance depuis le tableau de bord".into(),
            ..Ticket::default()
        };
        dashboard.record(
            &ticket,
            "failed",
            Some("antigravity_permission_denied"),
            true,
        );
        dashboard.publish(
            None,
            vec![],
            vec![],
            HashSet::from([String::from("69")]),
            HashMap::new(),
            None,
        );

        let detail_body = to_bytes(get(&router, "/api/v1/GH-69").await.into_body(), 4096)
            .await
            .unwrap();
        let detail: serde_json::Value = serde_json::from_slice(&detail_body).unwrap();
        assert_eq!(detail["retryable"], true);

        // Unsupported GET method -> 405 Method Not Allowed
        let method_not_allowed = get(&router, "/api/v1/GH-69/retry").await;
        assert_eq!(method_not_allowed.status(), StatusCode::METHOD_NOT_ALLOWED);

        // Cross-origin / non-loopback requests -> 403 Forbidden without sending command
        let forbidden_cases = [
            Request::builder()
                .method("POST")
                .uri("/api/v1/GH-69/retry")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/GH-69/retry")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "null")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/GH-69/retry")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:9999")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/GH-69/retry")
                .header(header::HOST, "127.0.0.1:8080")
                .header(SEC_FETCH_SITE, "cross-site")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/GH-69/retry")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::REFERER, "https://evil.example/attack")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/GH-69/retry")
                .header(header::HOST, "evil.example:8080")
                .body(Body::empty())
                .unwrap(),
        ];
        for request in forbidden_cases {
            let response = router.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            let body = to_bytes(response.into_body(), 4096).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&body).unwrap()["error"]["code"],
                "forbidden_origin"
            );
        }
        assert!(rx.try_recv().is_err());

        // Invalid JSON body -> 400 Bad Request
        let bad_body = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-69/retry")
                    .header(header::HOST, "127.0.0.1:8080")
                    .body(Body::from("{invalid"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_body.status(), StatusCode::BAD_REQUEST);

        // Same-origin browser request -> 202 Accepted
        let responder = tokio::spawn(async move {
            let OperatorCommand::Retry {
                identifier,
                clear_local_handoff,
                reply,
            } = rx.recv().await.unwrap()
            else {
                panic!("expected retry command");
            };
            assert_eq!(identifier, "GH-69");
            assert!(clear_local_handoff);
            let _ = reply.send(RetryCommandResult::Accepted {
                issue_id: "69".into(),
                issue_identifier: "GH-69".into(),
                previous_state: "blocked",
                cleared_local_handoff: false,
            });

            // 409 AlreadyRunning
            let OperatorCommand::Retry { reply, .. } = rx.recv().await.unwrap() else {
                panic!("expected retry command");
            };
            let _ = reply.send(RetryCommandResult::AlreadyRunning);

            // 409 NotRetryable
            let OperatorCommand::Retry { reply, .. } = rx.recv().await.unwrap() else {
                panic!("expected retry command");
            };
            let _ = reply.send(RetryCommandResult::NotRetryable);

            // 404 NotFound
            let OperatorCommand::Retry { reply, .. } = rx.recv().await.unwrap() else {
                panic!("expected retry command");
            };
            let _ = reply.send(RetryCommandResult::NotFound);

            // 500 Failed
            let OperatorCommand::Retry { reply, .. } = rx.recv().await.unwrap() else {
                panic!("expected retry command");
            };
            let _ = reply.send(RetryCommandResult::Failed("disk error".into()));
        });

        let accepted = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-69/retry")
                    .header(header::HOST, "127.0.0.1:8080")
                    .header(header::ORIGIN, "http://127.0.0.1:8080")
                    .header(SEC_FETCH_SITE, "same-origin")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        assert_eq!(accepted.headers()[header::CACHE_CONTROL], "no-store");
        let accepted_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(accepted.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(accepted_json["queued"], true);
        assert_eq!(accepted_json["issue_identifier"], "GH-69");
        assert_eq!(accepted_json["previous_state"], "blocked");
        assert_eq!(accepted_json["cleared_local_handoff"], false);

        // Local CLI request (no Origin) -> 409 AlreadyRunning
        let running = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-69/retry")
                    .header(header::HOST, "127.0.0.1:8080")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(running.status(), StatusCode::CONFLICT);
        let running_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(running.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(running_json["error"]["code"], "issue_already_running");

        // 409 NotRetryable
        let not_retryable = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-69/retry")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(not_retryable.status(), StatusCode::CONFLICT);
        let not_retryable_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(not_retryable.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(not_retryable_json["error"]["code"], "issue_not_retryable");

        // 404 NotFound
        let missing = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-404/retry")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        // 500 Failed
        let failed = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-69/retry")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let failed_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(failed.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(failed_json["error"]["code"], "retry_failed");

        responder.await.unwrap();

        // Channel closed -> 503 Service Unavailable
        let unavailable = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/GH-69/retry")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn refresh_endpoint_validates_same_origin_methods_body_coalescing_and_availability() {
        let (tx, mut rx) = mpsc::channel(8);
        let (_dashboard, state) = Dashboard::with_commands(Some(tx));
        let router = state.router();

        // Unsupported GET method on static /api/v1/refresh -> 405 Method Not Allowed (not 404 issue_not_found)
        let method_not_allowed = get(&router, "/api/v1/refresh").await;
        assert_eq!(method_not_allowed.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(method_not_allowed.headers()[header::ALLOW], "POST");
        assert_eq!(
            method_not_allowed.headers()[header::CACHE_CONTROL],
            "no-store"
        );
        let mna_body = to_bytes(method_not_allowed.into_body(), 4096)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&mna_body).unwrap()["error"]["code"],
            "method_not_allowed"
        );

        // Cross-origin / non-loopback requests -> 403 Forbidden without queueing refresh
        let forbidden_cases = [
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "null")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:9999")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(header::HOST, "127.0.0.1:8080")
                .header(SEC_FETCH_SITE, "cross-site")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::REFERER, "https://evil.example/attack")
                .body(Body::empty())
                .unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(header::HOST, "evil.example:8080")
                .body(Body::empty())
                .unwrap(),
        ];
        for request in forbidden_cases {
            let response = router.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            let body = to_bytes(response.into_body(), 4096).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&body).unwrap()["error"]["code"],
                "forbidden_origin"
            );
        }
        assert!(rx.try_recv().is_err());

        // Invalid / unknown / oversized JSON bodies -> 400 Bad Request
        let oversized = " ".repeat(MAX_OPERATOR_BODY_BYTES + 1);
        for invalid_body in ["{invalid", "[]", "null", r#"{"force":true}"#, &oversized] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/refresh")
                        .header(header::HOST, "127.0.0.1:8080")
                        .body(Body::from(invalid_body.to_owned()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            let body = to_bytes(response.into_body(), 4096).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&body).unwrap()["error"]["code"],
                "invalid_request"
            );
        }
        assert!(rx.try_recv().is_err());

        // First request (empty body, same-origin) -> 202 Accepted, coalesced: false
        let first = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/refresh")
                    .header(header::HOST, "127.0.0.1:8080")
                    .header(header::ORIGIN, "http://127.0.0.1:8080")
                    .header(SEC_FETCH_SITE, "same-origin")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::ACCEPTED);
        assert_eq!(first.headers()[header::CACHE_CONTROL], "no-store");
        let first_json: Value =
            serde_json::from_slice(&to_bytes(first.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(first_json["queued"], true);
        assert_eq!(first_json["coalesced"], false);
        assert_eq!(first_json["operations"], json!(["poll", "reconcile"]));
        assert!(crate::tracker::parse_date(first_json["requested_at"].as_str().unwrap()).is_some());

        // Second request while first is pending -> 202 Accepted, coalesced: true, no duplicate command
        let second = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/refresh")
                    .header(header::HOST, "127.0.0.1:8080")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(second.status(), StatusCode::ACCEPTED);
        let second_json: Value =
            serde_json::from_slice(&to_bytes(second.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(second_json["queued"], true);
        assert_eq!(second_json["coalesced"], true);
        assert_eq!(second_json["operations"], json!(["poll", "reconcile"]));

        // Drain the single queued Refresh command; while held, another request still coalesces
        let cmd = rx.recv().await.unwrap();
        assert!(matches!(cmd, OperatorCommand::Refresh(_)));
        assert!(rx.try_recv().is_err());

        let while_running = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/refresh")
                    .body(Body::from("  {}  "))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(while_running.status(), StatusCode::ACCEPTED);
        let while_running_json: Value =
            serde_json::from_slice(&to_bytes(while_running.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(while_running_json["coalesced"], true);
        assert!(rx.try_recv().is_err());

        // Drop guard to complete cycle -> next request triggers fresh refresh (coalesced: false)
        drop(cmd);
        let third = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/refresh")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(third.status(), StatusCode::ACCEPTED);
        let third_json: Value =
            serde_json::from_slice(&to_bytes(third.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(third_json["coalesced"], false);
        let cmd2 = rx.recv().await.unwrap();
        assert!(matches!(cmd2, OperatorCommand::Refresh(_)));
        drop(cmd2);

        // Closed channel -> 503 Service Unavailable
        drop(rx);
        let unavailable = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/refresh")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);
        let unavail_json: Value =
            serde_json::from_slice(&to_bytes(unavailable.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(unavail_json["error"]["code"], "orchestrator_unavailable");

        // Missing command channel -> 503 Service Unavailable
        let (_dash_no_cmd, state_no_cmd) = Dashboard::new();
        let no_cmd = state_no_cmd
            .router()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/refresh")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_cmd.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn state_and_issue_expose_sanitized_rate_limits_session_id_and_state() {
        let (mut dashboard, state) = Dashboard::new();
        let router = state.router();

        // Initial state has rate_limits: null
        let initial_body = to_bytes(get(&router, "/api/v1/state").await.into_body(), 65536)
            .await
            .unwrap();
        let initial: Value = serde_json::from_slice(&initial_body).unwrap();
        assert!(initial["rate_limits"].is_null());

        let mut stream = get(&router, "/api/v1/events")
            .await
            .into_body()
            .into_data_stream();
        assert!(next_state(&mut stream).await["rate_limits"].is_null());

        let ticket = Ticket {
            id: "81".into(),
            identifier: "GH-81".into(),
            title: "Conformité Symphony §13.7.2".into(),
            state: "In Progress".into(),
            ..Ticket::default()
        };
        dashboard.record(&ticket, "attempt_launched", None, false);

        // Publish active attempt before session_id is known + sanitized rate_limits
        let raw_limits = json!({
            "primary": { "usedPercent": 25, "resetsAt": 1700000000 },
            "remaining_tokens": 5000,
            "tokens": { "limit": 10000, "remaining": 5000 },
            "authorization": "Bearer super-secret-token",
            "headers": { "X-Api-Key": "sk-1234567890abcdef", "Authorization": "Bearer abc" },
            "access_token": "ghp_1234567890abcdef",
            "cookie": "session=secret",
            "raw": "raw-secret-blob",
            "note": "Bearer hidden-secret ghp_1234567890abcdef",
            "docs_url": "https://user:pass@api.example.com/limits?token=secret#frag"
        })
        .as_object()
        .unwrap()
        .clone();

        let started = Instant::now();
        dashboard.publish(
            None,
            vec![Active {
                issue_id: "81".into(),
                state: "In Progress".into(),
                session_id: None,
                agent_kind: AgentKind::Codex,
                resumed_from: None,
                resume_reason: None,
                quota_retry_at: None,
                attempt: 1,
                turn_count: 0,
                max_turns: 5,
                started_at: date(OffsetDateTime::now_utc()),
                tokens: None,
                phase: "running",
                started,
            }],
            vec![],
            HashSet::new(),
            HashMap::new(),
            Some(&raw_limits),
        );

        let sse_update = next_state(&mut stream).await;
        let state_body = to_bytes(get(&router, "/api/v1/state").await.into_body(), 65536)
            .await
            .unwrap();
        let snapshot: Value = serde_json::from_slice(&state_body).unwrap();
        for view in [&snapshot, &sse_update] {
            let limits = &view["rate_limits"];
            assert_eq!(limits["primary"]["usedPercent"], 25);
            assert_eq!(limits["primary"]["resetsAt"], 1700000000);
            assert_eq!(limits["remaining_tokens"], 5000);
            assert_eq!(limits["tokens"]["limit"], 10000);
            assert_eq!(limits["tokens"]["remaining"], 5000);
            assert_eq!(limits["note"], "Bearer [REDACTED] [REDACTED]");
            assert_eq!(limits["docs_url"], "https://api.example.com/limits");
            assert!(limits.get("authorization").is_none());
            assert!(limits.get("headers").is_none());
            assert!(limits.get("access_token").is_none());
            assert!(limits.get("cookie").is_none());
            assert!(limits.get("raw").is_none());
            let serialized = view.to_string();
            for secret in [
                "super-secret-token",
                "sk-1234567890abcdef",
                "ghp_1234567890abcdef",
                "hidden-secret",
                "raw-secret-blob",
                "user:pass",
                "token=secret",
            ] {
                assert!(!serialized.contains(secret), "leaked {secret}");
            }
            assert_eq!(view["running"][0]["state"], "In Progress");
            assert!(view["running"][0]["session_id"].is_null());
            assert_eq!(view["running"][0]["issue_identifier"], "GH-81");
            assert_eq!(view["running"][0]["max_turns"], 5);
            assert_eq!(view["running"][0]["agent_kind"], "codex");
        }

        let detail_before: Value = serde_json::from_slice(
            &to_bytes(get(&router, "/api/v1/GH-81").await.into_body(), 65536)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(detail_before["running"]["state"], "In Progress");
        assert!(detail_before["running"]["session_id"].is_null());

        // Publish with active session_id and updated state; all-secret rate_limits collapses to null
        let secret_only = json!({
            "raw": "only-secret",
            "headers": { "authorization": "Bearer xyz" }
        })
        .as_object()
        .unwrap()
        .clone();
        dashboard.publish(
            None,
            vec![Active {
                issue_id: "81".into(),
                state: "open".into(),
                session_id: Some("thread-1-turn-1".into()),
                agent_kind: AgentKind::Codex,
                resumed_from: None,
                resume_reason: None,
                quota_retry_at: None,
                attempt: 1,
                turn_count: 1,
                max_turns: 5,
                started_at: date(OffsetDateTime::now_utc()),
                tokens: None,
                phase: "running",
                started,
            }],
            vec![],
            HashSet::new(),
            HashMap::new(),
            Some(&secret_only),
        );

        let after_state: Value = serde_json::from_slice(
            &to_bytes(get(&router, "/api/v1/state").await.into_body(), 65536)
                .await
                .unwrap(),
        )
        .unwrap();
        assert!(after_state["rate_limits"].is_null());
        assert_eq!(after_state["running"][0]["state"], "open");
        assert_eq!(after_state["running"][0]["session_id"], "thread-1-turn-1");

        let detail_after: Value = serde_json::from_slice(
            &to_bytes(get(&router, "/api/v1/GH-81").await.into_body(), 65536)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(detail_after["running"]["state"], "open");
        assert_eq!(detail_after["running"]["session_id"], "thread-1-turn-1");
    }
}
