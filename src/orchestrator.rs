use crate::{
    agent::{Agent, Outcome, Run, SessionEvent},
    dashboard::{self, Dashboard, DashboardState, Tokens},
    tracker::{Ticket, Tracker},
    workflow::{AgentKind, Workflow},
    workspace::Workspaces,
};
use ::time::OffsetDateTime;
use serde_json::{Map, Value};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch},
    time::{self, Instant},
};

struct Running<T> {
    key: u64,
    agent_kind: AgentKind,
    ticket: Ticket,
    attempt: Option<u32>,
    path: PathBuf,
    workspaces: Workspaces,
    scope: String,
    tracker: Arc<T>,
    session: Option<String>,
    started_at: Instant,
    started_at_utc: OffsetDateTime,
    turn_count: u64,
    last_activity: Instant,
    reported_tokens: Tokens,
    stop: watch::Sender<bool>,
    stop_reason: Option<StopReason>,
    handing_off: bool,
}

fn accumulate_tokens(total: &mut u64, previous: &mut u64, reported: Option<u64>) {
    if let Some(reported) = reported
        && reported > *previous
    {
        *total = total.saturating_add(reported - *previous);
        *previous = reported;
    }
}

#[derive(Default)]
struct SessionMetrics {
    tokens: Tokens,
    ended_runtime: Duration,
    rate_limits: Option<Map<String, Value>>,
}

impl SessionMetrics {
    fn log<T>(&self, run: &Running<T>, active_runtime: Duration) {
        let rate_limits = self
            .rate_limits
            .as_ref()
            .map(|limits| serde_json::to_string(limits).expect("serializable JSON object"));
        tracing::info!(
            event = "session_metrics",
            issue_id = %run.ticket.id,
            issue_identifier = %run.ticket.identifier,
            attempt_key = run.key,
            session_id = run.session.as_deref(),
            input_tokens = self.tokens.input_tokens,
            output_tokens = self.tokens.output_tokens,
            total_tokens = self.tokens.total_tokens,
            seconds_running = self.ended_runtime.saturating_add(active_runtime).as_secs_f64(),
            rate_limits = rate_limits.as_deref(),
        );
    }
}

enum StopReason {
    Stalled,
    Withdrawn { terminal: bool },
}

struct Retry {
    ticket: Ticket,
    workspaces: Workspaces,
    attempt: u32,
    due: Instant,
    delay: Duration,
    queued_at: OffsetDateTime,
    reason: &'static str,
}

type Configure<T, A> = dyn Fn(&Workflow) -> Result<(Workspaces, T, A), String> + Send;

struct WorkflowSource<T, A> {
    path: PathBuf,
    content: String,
    configure: Box<Configure<T, A>>,
}

pub struct Orchestrator<T, A> {
    source: Option<WorkflowSource<T, A>>,
    workflow: Workflow,
    workspaces: Workspaces,
    tracker: Arc<T>,
    agent: A,
    running: Option<Running<T>>,
    metrics: SessionMetrics,
    dashboard: Option<Dashboard>,
    pending: HashMap<String, Retry>,
    blocked: HashSet<String>,
    cleanup_pending: HashMap<String, Workspaces>,
    next_key: u64,
    events: mpsc::UnboundedSender<SessionEvent>,
    receiver: mpsc::UnboundedReceiver<SessionEvent>,
}

impl<T: Tracker, A: Agent> Orchestrator<T, A> {
    pub fn new(workflow: Workflow, workspaces: Workspaces, tracker: T, agent: A) -> Self {
        let (events, receiver) = mpsc::unbounded_channel();
        Self {
            source: None,
            workflow,
            workspaces,
            tracker: Arc::new(tracker),
            agent,
            running: None,
            metrics: SessionMetrics::default(),
            dashboard: None,
            pending: HashMap::new(),
            blocked: HashSet::new(),
            cleanup_pending: HashMap::new(),
            next_key: 0,
            events,
            receiver,
        }
    }

    pub fn from_workflow(
        path: PathBuf,
        configure: impl Fn(&Workflow) -> Result<(Workspaces, T, A), String> + Send + 'static,
    ) -> Result<Self, String> {
        let content = Workflow::read(&path)?;
        let workflow = Workflow::parse_at(&path, &content)?;
        let (workspaces, tracker, agent) = configure(&workflow)?;
        let mut orchestrator = Self::new(workflow, workspaces, tracker, agent);
        orchestrator.source = Some(WorkflowSource {
            path,
            content,
            configure: Box::new(configure),
        });
        Ok(orchestrator)
    }

    pub fn dashboard_port(&self) -> Option<u16> {
        self.workflow.settings.server.port
    }

    pub fn enable_dashboard(&mut self) -> DashboardState {
        let (dashboard, state) = Dashboard::new();
        self.dashboard = Some(dashboard);
        state
    }

    fn publish_dashboard(&self) {
        let Some(dashboard) = &self.dashboard else {
            return;
        };
        let mut retrying: Vec<_> = self
            .pending
            .values()
            .map(|retry| dashboard::Retry {
                issue_id: retry.ticket.id.clone(),
                attempt: retry.attempt,
                due: retry.due,
                due_at: dashboard::deadline(retry.queued_at, retry.delay),
                reason: retry.reason,
            })
            .collect();
        retrying.sort_unstable_by(|a, b| (a.due, &a.issue_id).cmp(&(b.due, &b.issue_id)));
        dashboard.publish(
            self.running.as_ref().map(|run| dashboard::Active {
                issue_id: run.ticket.id.clone(),
                agent_kind: run.agent_kind,
                attempt: run.attempt.unwrap_or(0),
                turn_count: run.turn_count,
                started_at: dashboard::date(run.started_at_utc),
                started: run.started_at,
                tokens: (run.agent_kind == AgentKind::Codex).then(|| run.reported_tokens.clone()),
                phase: if run.stop_reason.is_some() {
                    "stopping"
                } else if run.handing_off {
                    "handing_off"
                } else {
                    "running"
                },
            }),
            retrying,
            self.metrics.tokens.clone(),
            self.metrics.ended_runtime,
        );
    }

    fn reload_workflow(&mut self) -> bool {
        let Some(source) = &mut self.source else {
            return true;
        };
        let reload = || {
            let content = Workflow::read(&source.path)?;
            if content == source.content {
                return Ok::<_, String>(None);
            }
            let workflow = Workflow::parse_at(&source.path, &content)?;
            let integrations = (source.configure)(&workflow)?;
            Ok(Some((content, workflow, integrations)))
        };
        match reload() {
            Ok(None) => true,
            Ok(Some((content, workflow, (workspaces, tracker, agent)))) => {
                let settings = &workflow.settings.tracker;
                let previous = &self.workflow.settings.tracker;
                if !settings.matches_scope(previous.scope()) {
                    self.pending.clear();
                    if let Some(dashboard) = &mut self.dashboard {
                        dashboard
                            .retain_active(self.running.as_ref().map(|run| run.ticket.id.as_str()));
                    }
                }
                if settings.provider != previous.provider {
                    self.tracker = Arc::new(tracker);
                }
                if let Some(run) = &mut self.running
                    && settings.matches_scope(&run.scope)
                {
                    run.tracker = self.tracker.clone();
                }
                source.content = content;
                self.workflow = workflow;
                self.workspaces = workspaces;
                self.agent = agent;
                tracing::info!(event = "workflow_reloaded", path = %source.path.display());
                true
            }
            Err(reason) => {
                tracing::error!(event = "workflow_reload_failed", path = %source.path.display(), %reason);
                false
            }
        }
    }

    pub async fn run(mut self, mut shutdown: watch::Receiver<bool>) {
        tokio::select! {
            biased;
            _ = cancelled(&mut shutdown) => return,
            _ = self.cleanup_terminal_workspaces() => {}
        }
        let mut ticks = time::interval(self.workflow.poll_interval());
        ticks.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        let mut dispatch_allowed = true;
        loop {
            // An overdue retry would wake the loop continuously until a poll validates the workflow.
            let due = if dispatch_allowed {
                self.pending.values().map(|retry| retry.due).min()
            } else {
                None
            };
            tokio::select! {
                biased;
                _ = cancelled(&mut shutdown) => break,
                Some(event) = self.receiver.recv() => match event {
                    SessionEvent::TurnCompleted { key, reply } => {
                        if let Some(run) = self.running.as_ref().filter(|run| run.key == key && run.stop_reason.is_none()) {
                            if let Some(dashboard) = &mut self.dashboard {
                                dashboard.record(&run.ticket, "turn_completed", None, false);
                            }
                            dispatch_allowed = self.reload_workflow();
                            let result = tokio::select! {
                                biased;
                                _ = cancelled(&mut shutdown) => break,
                                result = self.refresh_running() => result,
                            };
                            let _ = reply.send(result);
                        }
                    }
                    event => {
                        if matches!(event, SessionEvent::Finished { .. }) {
                            dispatch_allowed = self.reload_workflow();
                        }
                        self.event(event);
                    }
                },
                _ = wait_until(due) => {
                    dispatch_allowed = self.reload_workflow();
                    if dispatch_allowed {
                        tokio::select! { biased; _ = cancelled(&mut shutdown) => break, _ = self.retry_due() => {} }
                    }
                },
                _ = ticks.tick() => {
                    dispatch_allowed = self.reload_workflow();
                    tokio::select! { biased; _ = cancelled(&mut shutdown) => break, _ = self.poll(dispatch_allowed) => {} }
                },
            }
            self.publish_dashboard();
            let period = self.workflow.poll_interval();
            if ticks.period() != period {
                ticks = time::interval_at(Instant::now() + period, period);
                ticks.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
            }
        }
        if let Some(run) = &self.running {
            let _ = run.stop.send(true);
        }
        while self.running.is_some() {
            if let Some(event) = self.receiver.recv().await {
                self.event(event);
                self.publish_dashboard();
            }
        }
    }

    async fn refresh_running(&mut self) -> Result<(), Outcome> {
        let Some(run) = self
            .running
            .as_mut()
            .filter(|run| !matches!(run.stop_reason, Some(StopReason::Withdrawn { .. })))
        else {
            return Err(Outcome::Cancelled);
        };
        match run.tracker.refresh(&run.ticket).await {
            Ok(Some(ticket)) if self.workflow.eligible(&ticket) => {
                if ticket.url != run.ticket.url
                    && let Some(dashboard) = &mut self.dashboard
                {
                    dashboard.record(&ticket, "ticket_updated", None, false);
                }
                run.ticket = ticket;
                Ok(())
            }
            Ok(ticket) => {
                let terminal = ticket
                    .as_ref()
                    .is_some_and(|ticket| self.workflow.terminal(ticket));
                if run.handing_off && !terminal {
                    return Ok(());
                }
                run.stop_reason = Some(StopReason::Withdrawn { terminal });
                self.pending.remove(&run.ticket.id);
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.record(
                        &run.ticket,
                        "withdrawn",
                        Some("ticket_no_longer_eligible"),
                        false,
                    );
                }
                tracing::info!(event = "withdrawn", issue_id = %run.ticket.id,
                        issue_identifier = %run.ticket.identifier, attempt_key = run.key,
                        session_id = run.session.as_deref(), terminal);
                let _ = run.stop.send(true);
                Err(Outcome::Cancelled)
            }
            Err(reason) => {
                tracing::warn!(event = "refresh_failed", issue_id = %run.ticket.id, %reason);
                if let Some(dashboard) = &mut self.dashboard
                    && run.stop_reason.is_none()
                {
                    dashboard.record(
                        &run.ticket,
                        "refresh_failed",
                        Some("issue_refresh_failed"),
                        false,
                    );
                }
                Err(Outcome::Transient("issue_refresh_failed"))
            }
        }
    }

    async fn poll(&mut self, dispatch_allowed: bool) {
        if self.running.is_some() {
            self.stop_stalled();
            let _ = self.refresh_running().await;
            return;
        }
        if !dispatch_allowed {
            return;
        }
        match self
            .tracker
            .issues_by_states(&self.workflow.settings.tracker.active_states)
            .await
        {
            Ok(tickets) => {
                let mut candidates: Vec<_> = tickets
                    .into_iter()
                    .filter(|ticket| {
                        self.workflow.eligible(ticket)
                            && !self.pending.contains_key(&ticket.id)
                            && !self.blocked.contains(&ticket.id)
                    })
                    .collect();
                candidates.sort_by(|left, right| left.rank().cmp(&right.rank()));
                for ticket in candidates {
                    if !self.can_start(&ticket) {
                        continue;
                    }
                    self.start(ticket, None);
                    break;
                }
            }
            Err(reason) => tracing::warn!(event = "candidate_read_failed", %reason),
        }
    }

    fn stop_stalled(&mut self) {
        let Some(run) = self
            .running
            .as_mut()
            .filter(|run| run.stop_reason.is_none() && !run.handing_off)
        else {
            return;
        };
        let settings = &self.workflow.settings;
        let timeout_ms = match run.agent_kind {
            AgentKind::Antigravity => settings.antigravity.stall_timeout_ms,
            _ => settings.codex.stall_timeout_ms,
        };
        if timeout_ms <= 0 {
            return;
        }
        let idle = run.last_activity.elapsed();
        if idle > Duration::from_millis(timeout_ms as u64) {
            run.stop_reason = Some(StopReason::Stalled);
            if let Some(dashboard) = &mut self.dashboard {
                dashboard.record(&run.ticket, "attempt_stalled", Some("agent_stalled"), false);
            }
            tracing::info!(event = "attempt_stalled", issue_id = %run.ticket.id,
                issue_identifier = %run.ticket.identifier, attempt_key = run.key,
                session_id = run.session.as_deref(), idle_ms = idle.as_millis() as u64);
            let _ = run.stop.send(true);
            self.publish_dashboard();
        }
    }

    fn start(&mut self, ticket: Ticket, attempt: Option<u32>) {
        let prompt = match self.workflow.render(&ticket, attempt) {
            Ok(prompt) => prompt,
            Err(reason) => {
                tracing::error!(event = "attempt_blocked", issue_id = %ticket.id, %reason);
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.record(&ticket, "failed", Some("prompt_render_failed"), true);
                }
                self.blocked.insert(ticket.id);
                return;
            }
        };
        self.next_key += 1;
        let key = self.next_key;
        let path = self.workspaces.path(&ticket);
        let (stop, mut cancellation) = watch::channel(false);
        let agent_kind = self.workflow.settings.agent.kind;
        let events = self.events.clone();
        let workspace = self.workspaces.clone();
        let run = self.agent.run(
            Run {
                key,
                ticket: ticket.clone(),
                cwd: path.clone(),
                prompt,
                max_turns: self.workflow.settings.agent.max_turns,
            },
            cancellation.clone(),
            events.clone(),
        );
        tracing::info!(event = "attempt_launched", issue_id = %ticket.id, issue_identifier = %ticket.identifier,
            attempt, attempt_key = key, ?agent_kind, codex_metrics_available = (agent_kind == AgentKind::Codex));
        let started_at = Instant::now();
        if let Some(dashboard) = &mut self.dashboard {
            dashboard.record(&ticket, "attempt_launched", None, false);
        }
        self.running = Some(Running {
            key,
            agent_kind,
            ticket: ticket.clone(),
            attempt,
            path,
            workspaces: workspace.clone(),
            scope: self.workflow.settings.tracker.scope().into(),
            tracker: self.tracker.clone(),
            session: None,
            started_at,
            started_at_utc: OffsetDateTime::now_utc(),
            turn_count: 0,
            last_activity: started_at,
            reported_tokens: Tokens::default(),
            stop,
            stop_reason: None,
            handing_off: false,
        });
        tokio::spawn(async move {
            let outcome = match workspace.prepare(&ticket, &mut cancellation).await {
                Ok(_) if !*cancellation.borrow() => run.await,
                _ if *cancellation.borrow() => Outcome::Cancelled,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                    Outcome::Transient("workspace_clone_interrupted")
                }
                _ => Outcome::Permanent("workspace_preparation_failed"),
            };
            let _ = events.send(SessionEvent::Finished {
                key,
                outcome,
                finished_at: Instant::now(),
            });
        });
    }

    fn event(&mut self, event: SessionEvent) {
        let key = match &event {
            SessionEvent::Activity { key }
            | SessionEvent::Started { key, .. }
            | SessionEvent::Metrics { key, .. }
            | SessionEvent::HandoffStarted { key, .. }
            | SessionEvent::HandoffFailed { key }
            | SessionEvent::ReviewObserved { key, .. }
            | SessionEvent::Finished { key, .. }
            | SessionEvent::TurnCompleted { key, .. } => *key,
        };
        let Some(run) = self.running.as_mut().filter(|run| run.key == key) else {
            return;
        };
        match event {
            SessionEvent::Activity { .. } => {
                run.last_activity = Instant::now();
                if run.agent_kind == AgentKind::Antigravity
                    && run.stop_reason.is_none()
                    && let Some(dashboard) = &mut self.dashboard
                {
                    dashboard.record(&run.ticket, "agent_activity", None, false);
                }
            }
            SessionEvent::Metrics {
                usage, rate_limits, ..
            } => {
                let now = Instant::now();
                run.last_activity = now;
                if run.agent_kind != AgentKind::Codex {
                    return;
                }
                let previous = &mut run.reported_tokens;
                let tokens = &mut self.metrics.tokens;
                accumulate_tokens(
                    &mut tokens.input_tokens,
                    &mut previous.input_tokens,
                    usage.input_tokens,
                );
                accumulate_tokens(
                    &mut tokens.output_tokens,
                    &mut previous.output_tokens,
                    usage.output_tokens,
                );
                accumulate_tokens(
                    &mut tokens.total_tokens,
                    &mut previous.total_tokens,
                    usage.total_tokens,
                );
                if let Some(rate_limits) = rate_limits {
                    self.metrics.rate_limits = Some(rate_limits);
                }
                self.metrics.log(run, now - run.started_at);
                if let Some(dashboard) = &mut self.dashboard
                    && run.stop_reason.is_none()
                {
                    dashboard.record(&run.ticket, "metrics_updated", None, false);
                }
            }
            SessionEvent::TurnCompleted { .. } => {}
            SessionEvent::HandoffStarted { ready, .. } => {
                if run.stop_reason.is_none() && ready.send(()).is_ok() {
                    run.handing_off = true;
                    if let Some(dashboard) = &mut self.dashboard {
                        dashboard.record(&run.ticket, "handoff_started", None, false);
                    }
                }
            }
            SessionEvent::HandoffFailed { .. } => {
                run.handing_off = false;
                run.last_activity = Instant::now();
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.record(
                        &run.ticket,
                        "handoff_pending",
                        Some("review_handoff_pending"),
                        false,
                    );
                }
            }
            SessionEvent::ReviewObserved { observation, .. } => {
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.observe(&run.ticket, observation);
                }
            }
            SessionEvent::Started { session_id, .. } => {
                tracing::info!(event = "session_started", issue_id = %run.ticket.id,
                    issue_identifier = %run.ticket.identifier, attempt_key = key, agent_kind = ?run.agent_kind, %session_id);
                run.last_activity = Instant::now();
                run.session = Some(session_id);
                run.turn_count = run.turn_count.saturating_add(1);
                if let Some(dashboard) = &mut self.dashboard
                    && run.stop_reason.is_none()
                {
                    dashboard.record(&run.ticket, "turn_started", None, false);
                }
            }
            SessionEvent::Finished {
                outcome,
                finished_at,
                ..
            } => {
                let run = self.running.take().expect("checked active run");
                let duration = finished_at.saturating_duration_since(run.started_at);
                let outcome = match (&run.stop_reason, outcome) {
                    (Some(StopReason::Stalled), outcome)
                        if !matches!(outcome, Outcome::HandedOff | Outcome::ReviewReady) =>
                    {
                        Outcome::Transient("agent_stalled")
                    }
                    (None, Outcome::LocalHandoff) => {
                        match run.workspaces.mark_local_handoff(&run.ticket) {
                            Ok(()) => {
                                tracing::info!(event = "local_handoff", issue_id = %run.ticket.id,
                                    issue_identifier = %run.ticket.identifier, attempt_key = key,
                                    path = %run.path.display());
                                Outcome::LocalHandoff
                            }
                            Err(error) => {
                                tracing::error!(event = "local_handoff_failed", issue_id = %run.ticket.id,
                                    attempt_key = key, path = %run.path.display(), %error);
                                Outcome::Permanent("workspace_handoff_failed")
                            }
                        }
                    }
                    (_, outcome) => outcome,
                };
                tracing::info!(event = "attempt_finished", issue_id = %run.ticket.id,
                    issue_identifier = %run.ticket.identifier, attempt_key = key,
                    session_id = run.session.as_deref(), path = %run.path.display(), agent_kind = ?run.agent_kind, ?outcome,
                    duration_seconds = duration.as_secs_f64());
                if run.agent_kind == AgentKind::Codex {
                    self.metrics.ended_runtime =
                        self.metrics.ended_runtime.saturating_add(duration);
                    self.metrics.log(&run, Duration::ZERO);
                }
                let same_scope = self.workflow.settings.tracker.matches_scope(&run.scope);
                if let Some(dashboard) = &mut self.dashboard {
                    let (event, reason) = match (&run.stop_reason, &outcome) {
                        (Some(StopReason::Withdrawn { .. }), _) => {
                            ("withdrawn", Some("ticket_no_longer_eligible"))
                        }
                        (_, Outcome::Completed) => ("completed", None),
                        (_, Outcome::LocalHandoff) => ("local_handoff", None),
                        (_, Outcome::HandedOff) => ("published", None),
                        (_, Outcome::ReviewReady) => ("review_ready", None),
                        (_, Outcome::Transient(reason)) => ("retryable_failure", Some(*reason)),
                        (_, Outcome::Permanent(reason)) => ("failed", Some(*reason)),
                        (_, Outcome::Cancelled) => ("cancelled", None),
                    };
                    if same_scope {
                        dashboard.record(&run.ticket, event, reason, true);
                    } else {
                        dashboard.forget(&run.ticket.id);
                    }
                }
                if let Some(StopReason::Withdrawn { terminal }) = run.stop_reason {
                    if terminal {
                        self.cleanup(&run.ticket, run.workspaces);
                    }
                    return;
                }
                if !same_scope {
                    return;
                }
                let attempt = run.attempt.unwrap_or(0).saturating_add(1);
                match outcome {
                    Outcome::Completed => self.queue(
                        run.ticket,
                        run.workspaces,
                        attempt,
                        Duration::from_secs(1),
                        "continuation",
                        run.session.as_deref(),
                    ),
                    Outcome::Transient(reason) => self.queue(
                        run.ticket,
                        run.workspaces,
                        attempt,
                        self.backoff(attempt),
                        reason,
                        run.session.as_deref(),
                    ),
                    Outcome::HandedOff | Outcome::Permanent(_) => {
                        self.blocked.insert(run.ticket.id);
                    }
                    Outcome::LocalHandoff | Outcome::ReviewReady => {
                        self.pending.remove(&run.ticket.id);
                    }
                    Outcome::Cancelled => {}
                }
            }
        }
    }

    async fn cleanup_terminal_workspaces(&mut self) {
        match self
            .tracker
            .issues_by_states(&self.workflow.settings.tracker.terminal_states)
            .await
        {
            Ok(tickets) => {
                for ticket in tickets {
                    if self.workflow.terminal(&ticket) {
                        self.cleanup(&ticket, self.workspaces.clone());
                    }
                }
            }
            Err(reason) => tracing::warn!(event = "startup_terminal_read_failed", %reason),
        }
    }

    fn can_start(&mut self, ticket: &Ticket) -> bool {
        let ready = self
            .cleanup_pending
            .remove(&ticket.id)
            .is_none_or(|workspaces| self.cleanup(ticket, workspaces));
        if !ready {
            if let Some(dashboard) = &mut self.dashboard {
                dashboard.record(ticket, "failed", Some("workspace_cleanup_failed"), true);
            }
            return false;
        }
        match self.workspaces.locally_handed_off(ticket) {
            Ok(handed_off) => !handed_off,
            Err(error) => {
                tracing::error!(event = "local_handoff_unreadable", issue_id = %ticket.id,
                    path = %self.workspaces.path(ticket).display(), %error);
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.record(ticket, "failed", Some("workspace_handoff_failed"), true);
                }
                self.blocked.insert(ticket.id.clone());
                false
            }
        }
    }

    fn cleanup(&mut self, ticket: &Ticket, workspaces: Workspaces) -> bool {
        if let Err(error) = workspaces.cleanup(ticket) {
            tracing::warn!(event = "cleanup_failed", issue_id = %ticket.id,
                path = %workspaces.path(ticket).display(), %error);
            self.cleanup_pending.insert(ticket.id.clone(), workspaces);
            false
        } else {
            self.cleanup_pending.remove(&ticket.id);
            tracing::info!(event = "workspace_cleaned", issue_id = %ticket.id);
            true
        }
    }

    fn backoff(&self, attempt: u32) -> Duration {
        let factor = 1u64 << attempt.saturating_sub(1).min(63);
        Duration::from_millis(
            10_000u64
                .saturating_mul(factor)
                .min(self.workflow.settings.agent.max_retry_backoff_ms),
        )
    }

    fn queue(
        &mut self,
        ticket: Ticket,
        workspaces: Workspaces,
        attempt: u32,
        delay: Duration,
        reason: &'static str,
        session_id: Option<&str>,
    ) {
        let due = Instant::now() + delay;
        tracing::info!(event = "retry_scheduled", issue_id = %ticket.id,
            issue_identifier = %ticket.identifier, attempt, delay_ms = delay.as_millis() as u64,
            %reason, session_id);
        if let Some(dashboard) = &mut self.dashboard {
            dashboard.record(&ticket, "retry_scheduled", Some(reason), false);
        }
        self.pending.insert(
            ticket.id.clone(),
            Retry {
                ticket,
                workspaces,
                attempt,
                due,
                delay,
                queued_at: OffsetDateTime::now_utc(),
                reason,
            },
        );
    }

    async fn retry_due(&mut self) {
        let id = self
            .pending
            .iter()
            .filter(|(_, retry)| retry.due <= Instant::now())
            .min_by_key(|(_, retry)| retry.due)
            .map(|(id, _)| id.clone());
        let Some(retry) = id.and_then(|id| self.pending.remove(&id)) else {
            return;
        };
        match self.tracker.refresh(&retry.ticket).await {
            Ok(Some(ticket)) if self.workflow.terminal(&ticket) => {
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.record(
                        &ticket,
                        "retry_withdrawn",
                        Some("ticket_no_longer_eligible"),
                        false,
                    );
                }
                self.cleanup(&ticket, retry.workspaces);
            }
            Ok(Some(ticket)) if self.workflow.eligible(&ticket) => {
                if self.running.is_none() {
                    if self.can_start(&ticket) {
                        self.start(ticket, Some(retry.attempt));
                    }
                } else {
                    self.queue(
                        ticket,
                        retry.workspaces,
                        retry.attempt,
                        self.backoff(retry.attempt),
                        "slot_unavailable",
                        None,
                    );
                }
            }
            Ok(ticket) => {
                if let Some(dashboard) = &mut self.dashboard {
                    dashboard.record(
                        ticket.as_ref().unwrap_or(&retry.ticket),
                        "retry_withdrawn",
                        Some("ticket_no_longer_eligible"),
                        false,
                    );
                }
            }
            Err(reason) => {
                tracing::warn!(event = "refresh_failed", issue_id = %retry.ticket.id, %reason);
                self.queue(
                    retry.ticket,
                    retry.workspaces,
                    retry.attempt,
                    self.backoff(retry.attempt),
                    "issue_refresh_failed",
                    None,
                );
            }
        }
    }
}

async fn wait_until(due: Option<Instant>) {
    match due {
        Some(due) => time::sleep_until(due).await,
        None => std::future::pending().await,
    }
}

async fn cancelled(shutdown: &mut watch::Receiver<bool>) {
    let _ = shutdown.wait_for(|requested| *requested).await;
}
