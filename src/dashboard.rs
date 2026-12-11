//! Read-only projection of the orchestrator and its same-origin HTTP interface.

use crate::{
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, CiStatus, ReviewObservation, TokenUsage,
        sanitize_turn_summary,
    },
    tracker::Ticket,
    workflow::AgentKind,
    workspace::{GitOverview, Workspaces},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{
        IntoResponse, Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::get,
};
use serde::Serialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    convert::Infallible,
    io,
    net::Ipv4Addr,
    sync::Arc,
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{net::TcpListener, sync::watch, time::Instant};

pub const MAX_ACTIVITY_STEPS: usize = 50;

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
    event: &'static str,
    at: String,
    reason: Option<&'static str>,
}

impl Stamp {
    fn new(event: &'static str, reason: Option<&'static str>) -> Self {
        Self {
            event,
            at: date(OffsetDateTime::now_utc()),
            reason,
        }
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct Ci {
    status: CiStatus,
    observed_at: String,
    run_url: Option<String>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Review {
    pull_url: String,
    commit: String,
    awaiting_review: bool,
    ci: Option<Ci>,
}

#[derive(Clone, PartialEq, Serialize)]
struct Issue {
    issue_id: String,
    issue_identifier: String,
    issue_title: String,
    issue_url: Option<String>,
    last_event: Stamp,
    last_result: Option<Stamp>,
    review: Option<Review>,
    current_activity: Option<ActivityStep>,
    #[serde(skip)]
    activity: VecDeque<ActivityStep>,
    #[serde(skip)]
    last_turn_summary: Option<String>,
    #[serde(skip)]
    workspace: Option<Workspaces>,
}

impl Issue {
    fn push_activity(&mut self, step: ActivityStep) {
        if let Some(last) = self.activity.back_mut()
            && last.kind == step.kind
            && last.summary == step.summary
            && last.status == step.status
        {
            last.at = step.at.clone();
        } else {
            if self.activity.len() >= MAX_ACTIVITY_STEPS {
                self.activity.pop_front();
            }
            self.activity.push_back(step.clone());
        }
        self.current_activity = Some(step);
    }
}

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct Active {
    #[serde(skip)]
    pub issue_id: String,
    pub agent_kind: AgentKind,
    pub resumed_from: Option<AgentKind>,
    pub resume_reason: Option<&'static str>,
    pub quota_retry_at: Option<String>,
    pub attempt: u32,
    pub turn_count: u64,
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
    pub reason: &'static str,
    pub agent_kind: Option<AgentKind>,
}

#[derive(Default, PartialEq)]
struct Projection {
    issues: BTreeMap<String, Issue>,
    pub running: Vec<Active>,
    pub retrying: Vec<Retry>,
    pub metrics_by_agent: HashMap<AgentKind, Totals>,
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
    reason: &'static str,
    agent_kind: Option<AgentKind>,
}

#[derive(Serialize)]
struct IssueDetail<'a> {
    #[serde(flatten)]
    issue: &'a Issue,
    running: Option<ActiveRow<'a>>,
    retry: Option<RetryRow<'a>>,
    activity: Vec<&'a ActivityStep>,
    last_turn_summary: Option<&'a str>,
    git: Option<GitOverview>,
}

pub(crate) struct Dashboard {
    sender: watch::Sender<Arc<Projection>>,
    issues: BTreeMap<String, Issue>,
}

impl Dashboard {
    pub fn new() -> (Self, DashboardState) {
        let (sender, receiver) = watch::channel(Arc::new(Projection::default()));
        (
            Self {
                sender,
                issues: BTreeMap::new(),
            },
            DashboardState(receiver),
        )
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
        reason: Option<&'static str>,
        result: bool,
    ) {
        let step = lifecycle_step(event, reason);
        self.record_with_step(ticket, event, reason, result, step);
    }

    fn record_with_step(
        &mut self,
        ticket: &Ticket,
        event: &'static str,
        reason: Option<&'static str>,
        result: bool,
        step: Option<ActivityStep>,
    ) {
        let stamp = Stamp::new(event, reason);
        let issue = self.ensure_issue(ticket, stamp.clone());
        if result {
            issue.last_result = Some(stamp.clone());
        }
        issue.last_event = stamp;
        if let Some(step) = step {
            issue.push_activity(step);
        }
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
        let step = ActivityStep::new(ActivityKind::Lifecycle, &summary, Some(ActivityStatus::Running));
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

    pub fn retain_active(&mut self, is_active: impl Fn(&str) -> bool) {
        self.issues.retain(|key, _| is_active(key));
    }

    pub fn forget(&mut self, id: &str) {
        self.issues.remove(id);
    }

    pub fn publish(
        &self,
        running: Vec<Active>,
        retrying: Vec<Retry>,
        metrics_by_agent: HashMap<AgentKind, Totals>,
    ) {
        let projection = Projection {
            issues: self.issues.clone(),
            running,
            retrying,
            metrics_by_agent,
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
        AgentKind::Unknown => "Agent",
    }
}

fn lifecycle_step(event: &'static str, reason: Option<&'static str>) -> Option<ActivityStep> {
    let (base, status) = match event {
        "attempt_launched" => ("Tentative lancée", ActivityStatus::Running),
        "turn_started" => ("Tour démarré", ActivityStatus::Running),
        "turn_completed" => ("Tour terminé", ActivityStatus::Completed),
        "pull_request_observed" => ("PR observée", ActivityStatus::Completed),
        "ci_observed" => ("CI observée", ActivityStatus::Running),
        "handoff_started" => ("Remise en revue en cours", ActivityStatus::Running),
        "handoff_pending" => ("Remise en revue en attente", ActivityStatus::Running),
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
            reason: retry.reason,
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
            "counts": { "running": running.len(), "retrying": retrying.len() },
            "running": running,
            "retrying": retrying,
            "issues": self.issues.values().collect::<Vec<_>>(),
            "agent_totals": global.json(),
            "metrics_by_agent": by_agent,
            "codex_totals": codex.json(),
        })
    }
}

/// A reader can clone the current state without waiting for an orchestration tick.
#[derive(Clone)]
pub struct DashboardState(watch::Receiver<Arc<Projection>>);

impl DashboardState {
    pub fn router(self) -> Router {
        Router::new()
            .route("/", get(index))
            .route("/assets/{name}", get(asset))
            .route("/api/v1/state", get(state))
            .route("/api/v1/events", get(events))
            .route("/api/v1/{identifier}", get(issue))
            .with_state(self)
    }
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
    let projection = state.0.borrow().clone();
    no_store(Json(projection.snapshot()))
}

async fn issue(
    State(state): State<DashboardState>,
    Path(identifier): Path<String>,
) -> impl IntoResponse {
    let projection = state.0.borrow().clone();
    let Some(issue) = projection
        .issues
        .values()
        .find(|issue| issue.issue_identifier == identifier)
    else {
        return no_store((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": { "code": "issue_not_found", "message": "Issue not found" } })),
        ))
        .into_response();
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
    no_store(Json(IssueDetail {
        issue,
        running,
        retry,
        activity: issue.activity.iter().collect(),
        last_turn_summary: issue.last_turn_summary.as_deref(),
        git,
    }))
    .into_response()
}

async fn events(State(state): State<DashboardState>) -> impl IntoResponse {
    let stream =
        futures_util::stream::unfold((state.0, true), |(mut receiver, initial)| async move {
            if !initial {
                receiver.changed().await.ok()?;
            }
            let projection = receiver.borrow_and_update().clone();
            let event = Event::default()
                .event("state")
                .json_data(projection.snapshot())
                .expect("snapshot is serializable");
            Some((Ok::<_, Infallible>(event), (receiver, false)))
        });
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
            dashboard.publish(vec![], vec![], HashMap::new());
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
        let response = get(&router, "/").await;
        if ASSETS.is_empty() {
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            return;
        }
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
            format!("Résumé final TOKEN=ghp_1234567890abcdef {}", "x".repeat(2500)),
        );
        dashboard.publish(vec![], vec![], HashMap::new());

        let state_body = to_bytes(get(&router, "/api/v1/state").await.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let state_json: serde_json::Value = serde_json::from_slice(&state_body).unwrap();
        assert_eq!(state_json["issues"][0]["issue_title"], "Fil d'activité en direct");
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
        assert_eq!(summary.chars().count(), crate::agent::MAX_TURN_SUMMARY_CHARS);
        assert!(!summary.contains("ghp_1234567890abcdef"));
        assert!(summary.contains("TOKEN=[REDACTED]"));
        assert!(!detail.to_string().contains("token=secret"));
    }
}
