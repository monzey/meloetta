use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use futures_util::StreamExt;
use meloetta::{
    adapters::{antigravity::Antigravity, claude::Claude, codex::Codex},
    agent::{
        Agent, CiObservation, CiStatus, MergeConflict, Outcome, ReadyReview, ReviewCheck,
        ReviewObservation, ReviewOutcome, ReviewTarget, Run, SecretRedactor, SessionEvent,
        TokenUsage, TurnDecision,
    },
    orchestrator::{DrainHandle, NotificationEvent, NotificationKind, Notifier, Orchestrator},
    tracker::{Blocker, Routing, Ticket, Tracker, normalized},
    workflow::{
        AgentKind, AntigravitySettings, ClaudeSettings, CodexSettings, HooksSettings, Workflow,
    },
    workspace::{WorkspaceBaseSync, Workspaces},
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{self, Write},
    path::{Path, PathBuf},
    pin::Pin,
    process::Command,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{Instant, advance, timeout},
};
use tower::ServiceExt;

#[derive(Default)]
struct State {
    pull_closed: Option<Result<bool, String>>,
    tickets: Vec<Ticket>,
    reads: usize,
    refreshes: usize,
    materializations: usize,
    fail_reads: bool,
    fail_refresh_for: Option<String>,
    terminal_read_error: Option<&'static str>,
    on_refresh: Option<Withdrawal>,
}

enum Withdrawal {
    Missing,
    Inactive,
    Terminal,
    Unroutable,
    Unlabelled,
    Unavailable,
}

#[derive(Clone, Default)]
struct FakeTracker(Arc<Mutex<State>>);

impl Tracker for FakeTracker {
    async fn issue_by_identifier(
        &self,
        identifier: &str,
        _: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .tickets
            .iter()
            .find(|ticket| ticket.identifier == identifier)
            .cloned())
    }

    fn can_refresh(&self, ticket: &Ticket) -> bool {
        self.0
            .lock()
            .unwrap()
            .tickets
            .iter()
            .find(|current| current.id == ticket.id)
            .is_none_or(|current| current.native_ref == ticket.native_ref)
    }

    async fn issues_by_states(
        &self,
        states: &[String],
        _: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        let mut state = self.0.lock().unwrap();
        state.reads += 1;
        if state.fail_reads {
            return Err("unavailable".into());
        }
        if let Some(reason) = state.terminal_read_error
            && states == ["closed"]
        {
            return Err(reason.into());
        }
        Ok(state
            .tickets
            .iter()
            .filter(|ticket| states.contains(&normalized(&ticket.state)))
            .cloned()
            .collect())
    }
    async fn materialize_attachments(
        &self,
        ticket: &Ticket,
        _workspace: &std::path::Path,
        _cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Vec<meloetta::tracker::Attachment> {
        let mut state = self.0.lock().unwrap();
        state.materializations += 1;
        if ticket
            .description
            .as_deref()
            .is_some_and(|description| description.contains("maquette.png"))
        {
            return vec![meloetta::tracker::Attachment {
                path: ".meloetta/attachments/01-maquette.png".into(),
                alt: "maquette".into(),
                filename: "01-maquette.png".into(),
                status: "available".into(),
                media: "png".into(),
                reason: String::new(),
            }];
        }
        Vec::new()
    }

    async fn refresh(&self, ticket: &Ticket, _: Routing<'_>) -> Result<Option<Ticket>, String> {
        let mut state = self.0.lock().unwrap();
        state.refreshes += 1;
        match state.on_refresh.take() {
            Some(Withdrawal::Missing) => state.tickets.clear(),
            Some(Withdrawal::Inactive) => state.tickets[0].state = "inactive".into(),
            Some(Withdrawal::Terminal) => state.tickets[0].state = "closed".into(),
            Some(Withdrawal::Unroutable) => state.tickets[0].dispatchable = false,
            Some(Withdrawal::Unlabelled) => state.tickets[0].labels.clear(),
            Some(Withdrawal::Unavailable) => state.fail_reads = true,
            None => {}
        }
        if state.fail_reads || state.fail_refresh_for.as_ref() == Some(&ticket.id) {
            return Err("unavailable".into());
        }
        Ok(state
            .tickets
            .iter()
            .find(|current| current.id == ticket.id)
            .cloned())
    }
}

struct Launch {
    run: Run,
    stop: watch::Receiver<bool>,
    finish: oneshot::Sender<Outcome>,
    events: mpsc::UnboundedSender<SessionEvent>,
}

struct FakeAgent {
    launches: mpsc::UnboundedSender<Launch>,
    announce_session: bool,
    review: Option<FakeReview>,
}

#[derive(Clone)]
struct FakeReview {
    tracker: FakeTracker,
    checks: Arc<Mutex<VecDeque<ReviewCheck>>>,
    base_syncs: Arc<Mutex<usize>>,
    ready: Arc<Mutex<Vec<(String, ReviewTarget, ReviewOutcome)>>>,
}

impl Agent for FakeAgent {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        kind == AgentKind::Codex
    }

    async fn pull_closed(&self, url: &str) -> Result<bool, String> {
        let Some(review) = &self.review else {
            return Ok(false);
        };
        assert_eq!(url, review_target().pull_url);
        review
            .tracker
            .0
            .lock()
            .unwrap()
            .pull_closed
            .clone()
            .unwrap_or(Ok(false))
    }

    async fn ready_reviews(&self) -> Result<Vec<ReadyReview>, String> {
        Ok(self
            .review
            .as_ref()
            .map(|review| {
                review
                    .ready
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|(id, target, _)| ReadyReview {
                        identifier: id.clone(),
                        target: target.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn check_ready_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        _: bool,
    ) -> ReviewOutcome {
        assert!(cwd.join(".git/meloetta-owner").is_file());
        self.review
            .as_ref()
            .unwrap()
            .ready
            .lock()
            .unwrap()
            .iter()
            .find(|(id, candidate, _)| {
                *id == ticket.identifier && candidate.number == target.number
            })
            .map(|(_, _, outcome)| outcome.clone())
            .unwrap_or(ReviewOutcome::Blocked)
    }

    async fn reactivate_review(
        &self,
        ticket: &Ticket,
        _: &Path,
        target: &ReviewTarget,
        _: Option<&MergeConflict>,
    ) -> Result<bool, ReviewOutcome> {
        let review = self.review.as_ref().unwrap();
        review
            .ready
            .lock()
            .unwrap()
            .retain(|(_, candidate, _)| candidate.number != target.number);
        let mut state = review.tracker.0.lock().unwrap();
        let issue = state
            .tickets
            .iter_mut()
            .find(|issue| issue.id == ticket.id)
            .unwrap();
        assert!(issue.labels.is_empty());
        issue.labels.push("meloetta".into());
        Ok(true)
    }

    async fn inspect_review(
        &self,
        _ticket: &Ticket,
        _cwd: &Path,
        _target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        self.review.as_ref()?.checks.lock().unwrap().pop_front()
    }

    async fn follow_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        let review = self.review.as_ref()?;
        assert!(cwd.exists());
        assert_eq!(target.number, 42);
        assert!(target.commit == "a".repeat(40) || target.commit == "c".repeat(40));
        let check = review
            .checks
            .lock()
            .unwrap()
            .pop_front()
            .expect("unexpected CI check");
        if check.outcome == ReviewOutcome::Ready {
            let mut state = review.tracker.0.lock().unwrap();
            let issue = state
                .tickets
                .iter_mut()
                .find(|issue| issue.id == ticket.id)
                .unwrap();
            assert_eq!(issue.labels, ["meloetta"]);
            issue.labels.clear();
        }
        Some(check)
    }

    async fn sync_review_base(
        &self,
        cwd: &Path,
        conflict: &MergeConflict,
    ) -> Result<String, String> {
        assert!(cwd.join(".git").is_dir());
        assert_eq!(conflict.base, "main");
        assert_eq!(conflict.base_sha, "b".repeat(40));
        let mut syncs = self.review.as_ref().unwrap().base_syncs.lock().unwrap();
        *syncs += 1;
        if *syncs == 1 {
            return Err("temporary fetch failure".into());
        }
        Ok("refs/remotes/meloetta/main".into())
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let sender = self.launches.clone();
        let announce_session = self.announce_session;
        async move {
            let mut run = run;
            run.apply_prepared_prompt();
            let (finish, outcome) = oneshot::channel();
            if announce_session {
                let _ = events.send(SessionEvent::Started {
                    key: run.key,
                    session_id: format!("fake-{}", run.key),
                });
            }
            sender
                .send(Launch {
                    run,
                    stop,
                    finish,
                    events,
                })
                .ok()
                .unwrap();
            outcome.await.unwrap_or(Outcome::Cancelled)
        }
    }
}

struct Fixture {
    _temp: tempfile::TempDir,
    workspaces: Workspaces,
    tracker: FakeTracker,
    launches: mpsc::UnboundedReceiver<Launch>,
    shutdown: watch::Sender<bool>,
    drain: DrainHandle,
    task: tokio::task::JoinHandle<()>,
}

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

fn ticket(id: &str, priority: i64) -> Ticket {
    Ticket {
        id: id.into(),
        identifier: id.into(),
        title: id.into(),
        description: Some(format!("change {id}")),
        priority: Some(priority),
        state: "open".into(),
        labels: vec!["meloetta".into()],
        dispatchable: true,
        ..Ticket::default()
    }
}

fn workspace_fixture(poll_ms: u64, max_turns: u64) -> (tempfile::TempDir, Workspaces, Workflow) {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    std::fs::create_dir(&source).unwrap();
    git(&source, &["init", "-q"]);
    std::fs::write(source.join("sample.txt"), "initial").unwrap();
    git(&source, &["add", "sample.txt"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    let root = temp.path().join("workspaces");
    let workspaces = Workspaces::new(&root, &source).unwrap();
    let workflow_path = temp.path().join("WORKFLOW.md");
    std::fs::write(&workflow_path, format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $GITHUB_TEST_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: {}\n  source: {}\npolling:\n  interval_ms: {poll_ms}\nagent:\n  max_concurrent_agents: 1\n  max_retry_backoff_ms: 12000\n  max_turns: {max_turns}\n---\n{{{{ issue.description }}}}",
            root.display(), source.display()
        )).unwrap();
    let workflow = Workflow::load(&workflow_path).unwrap();
    (temp, workspaces, workflow)
}

impl Fixture {
    fn new(tickets: Vec<Ticket>) -> Self {
        Self::with_stall_timeout(tickets, None)
    }

    fn with_stall_timeout(tickets: Vec<Ticket>, stall_timeout_ms: Option<i64>) -> Self {
        let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
        if let Some(timeout) = stall_timeout_ms {
            workflow.settings.codex.stall_timeout_ms = timeout;
        }
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = tickets;
        Self::with_tracker(
            temp,
            workspaces,
            workflow,
            tracker,
            stall_timeout_ms.is_none(),
        )
    }

    fn concurrent(tickets: Vec<Ticket>, limits: &str) -> (Self, Router) {
        let (temp, workspaces, _) = workspace_fixture(100, 1);
        let path = temp.path().join("WORKFLOW.md");
        let config = std::fs::read_to_string(path)
            .unwrap()
            .replace("  max_concurrent_agents: 1", limits);
        let mut workflow = Workflow::parse(&config).unwrap();
        workflow
            .settings
            .tracker
            .active_states
            .push("queued".into());
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = tickets;
        let (launch, launches) = mpsc::unbounded_channel();
        let mut runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session: false,
                review: None,
            },
        );
        let dashboard = runner.enable_dashboard().router();
        (
            Self::spawn(temp, workspaces, tracker, launches, runner),
            dashboard,
        )
    }

    fn with_tracker(
        temp: tempfile::TempDir,
        workspaces: Workspaces,
        workflow: Workflow,
        tracker: FakeTracker,
        announce_session: bool,
    ) -> Self {
        let (launch, launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session,
                review: None,
            },
        );
        Self::spawn(temp, workspaces, tracker, launches, runner)
    }

    fn spawn<A: Agent + Send + 'static>(
        temp: tempfile::TempDir,
        workspaces: Workspaces,
        tracker: FakeTracker,
        launches: mpsc::UnboundedReceiver<Launch>,
        runner: Orchestrator<FakeTracker, A>,
    ) -> Self {
        let (shutdown, receiver) = watch::channel(false);
        let drain = runner.drain_handle();
        let task = tokio::spawn(runner.run(receiver));
        Self {
            _temp: temp,
            workspaces,
            tracker,
            launches,
            shutdown,
            drain,
            task,
        }
    }

    fn with_reload(tickets: Vec<Ticket>) -> (Self, FakeTracker) {
        let (temp, workspaces, _) = workspace_fixture(100, 1);
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = tickets;
        let other = FakeTracker::default();
        let first = tracker.clone();
        let second = other.clone();
        let (launch, launches) = mpsc::unbounded_channel();
        let runner =
            Orchestrator::from_workflow(temp.path().join("WORKFLOW.md"), move |workflow| {
                let settings = &workflow.settings;
                let workspaces =
                    Workspaces::new(&settings.workspace.root, &settings.workspace.source)
                        .map_err(|error| format!("invalid workspace configuration: {error}"))?;
                let tracker = if settings.tracker.issue_repository() == "test/project" {
                    first.clone()
                } else {
                    second.clone()
                };
                Ok((
                    workspaces,
                    tracker,
                    FakeAgent {
                        launches: launch.clone(),
                        announce_session: false,
                        review: None,
                    },
                ))
            })
            .unwrap();
        (
            Self::spawn(temp, workspaces, tracker, launches, runner),
            other,
        )
    }

    fn workflow_path(&self) -> PathBuf {
        self._temp.path().join("WORKFLOW.md")
    }

    fn replace_workflow(&self, content: &str) {
        let replacement = self.workflow_path().with_extension("new");
        std::fs::write(&replacement, content).unwrap();
        std::fs::rename(replacement, self.workflow_path()).unwrap();
    }

    async fn launch(&mut self) -> Launch {
        wait_for_launch(&mut self.launches).await
    }

    async fn stop(self) {
        self.shutdown.send(true).unwrap();
        timeout(Duration::from_secs(2), self.task)
            .await
            .unwrap()
            .unwrap();
    }

    fn recovery_file(&self) -> PathBuf {
        self._temp.path().join("workspaces/.meloetta-recovery.json")
    }

    async fn reboot(
        self,
        configure: impl FnOnce(&mut Workflow),
        review: Option<FakeReview>,
    ) -> (Self, Router) {
        let Self {
            _temp,
            workspaces,
            tracker,
            shutdown,
            task,
            ..
        } = self;
        let _ = shutdown.send(true);
        match timeout(Duration::from_secs(2), task).await.unwrap() {
            Ok(()) => {}
            Err(error) => assert!(error.is_cancelled(), "{error}"),
        }
        let mut workflow = Workflow::load(&_temp.path().join("WORKFLOW.md")).unwrap();
        configure(&mut workflow);
        let (sender, launches) = mpsc::unbounded_channel();
        let mut runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: sender,
                announce_session: false,
                review,
            },
        );
        let dashboard = runner.enable_dashboard().router();
        (
            Self::spawn(_temp, workspaces, tracker, launches, runner),
            dashboard,
        )
    }
}

async fn wait_for_launch(launches: &mut mpsc::UnboundedReceiver<Launch>) -> Launch {
    // Clone completion depends on real filesystem I/O. Keep the clock paused while Git runs.
    for _ in 0..2000 {
        if let Ok(launch) = launches.try_recv() {
            return launch;
        }
        std::thread::sleep(Duration::from_millis(1));
        tokio::task::yield_now().await;
    }
    panic!("no launch")
}

struct ObservedCodex(Codex, mpsc::UnboundedSender<String>);

impl Agent for ObservedCodex {
    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let attempt = self.0.run(run, stop, events);
        let finished = self.1.clone();
        async move {
            let outcome = attempt.await;
            finished.send(format!("{outcome:?}")).unwrap();
            outcome
        }
    }
}

async fn run_codex_fixture(
    limit: u64,
    withdrawal: Option<Withdrawal>,
    fail_second: bool,
    expected_turns: usize,
    expected_refreshes: usize,
    expected_outcome: &str,
) {
    let (temp, workspaces, workflow) = workspace_fixture(60_000, limit);
    let log_dir = temp.path();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let mode = if fail_second { "fail" } else { "" };
    let settings = CodexSettings {
        command: format!("exec bash '{script}' '{mode}' '{}'", log_dir.display()),
        ..CodexSettings::default()
    };
    let terminal = matches!(withdrawal, Some(Withdrawal::Terminal));
    let tracker = FakeTracker::default();
    let mut issue = ticket("first", 1);
    issue.description = Some("fixture prompt".into());
    let path = workspaces.path(&issue);
    {
        let mut state = tracker.0.lock().unwrap();
        state.tickets.push(issue);
        state.on_refresh = withdrawal;
    }
    let (finished, mut results) = mpsc::unbounded_channel();
    let (shutdown, receiver) = watch::channel(false);
    let runner = Orchestrator::new(
        workflow,
        workspaces,
        tracker.clone(),
        ObservedCodex(
            Codex::new(settings, "MELOETTA_TEST_SECRET".into()),
            finished,
        ),
    );
    let task = tokio::spawn(runner.run(receiver));
    let result = timeout(Duration::from_secs(8), results.recv())
        .await
        .unwrap();
    let requests = std::fs::read_to_string(log_dir.join("fixture-turn-requests")).unwrap();
    assert_eq!(
        result.as_deref(),
        Some(expected_outcome),
        "turn requests: {requests}"
    );
    shutdown.send(true).unwrap();
    timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tracker.0.lock().unwrap().refreshes, expected_refreshes);
    assert_eq!(path.exists(), !terminal);
    assert_eq!(
        std::fs::read_to_string(log_dir.join("fixture-processes")).unwrap(),
        "started\n"
    );
    assert_eq!(requests.lines().count(), expected_turns);
    let turns = std::fs::read_to_string(log_dir.join("fixture-turns")).unwrap();
    let expected_ids = std::iter::once("fixture-turn".to_owned())
        .chain((2..).map(|number| format!("fixture-turn-{number}")))
        .take(expected_turns)
        .collect::<Vec<_>>();
    assert_eq!(turns.lines().collect::<Vec<_>>(), expected_ids);
}

#[tokio::test]
async fn codex_reuses_the_session_until_the_configured_limit() {
    run_codex_fixture(1, None, false, 1, 1, "Completed").await;
    run_codex_fixture(2, None, false, 2, 2, "Completed").await;
    run_codex_fixture(3, None, false, 3, 3, "Completed").await;
}

#[tokio::test]
async fn codex_stops_when_the_ticket_is_withdrawn_between_turns() {
    for withdrawal in [
        Withdrawal::Missing,
        Withdrawal::Inactive,
        Withdrawal::Terminal,
        Withdrawal::Unroutable,
        Withdrawal::Unlabelled,
    ] {
        run_codex_fixture(3, Some(withdrawal), false, 1, 1, "Cancelled").await;
    }
    run_codex_fixture(1, Some(Withdrawal::Terminal), false, 1, 1, "Cancelled").await;
}

#[tokio::test]
async fn codex_stops_on_a_failed_turn_or_refresh() {
    run_codex_fixture(3, None, true, 2, 1, "Permanent(\"agent_turn_failed\")").await;
    run_codex_fixture(
        3,
        Some(Withdrawal::Unavailable),
        false,
        1,
        1,
        "Transient(\"issue_refresh_failed\")",
    )
    .await;
}

async fn step(ms: u64) {
    advance(Duration::from_millis(ms)).await;
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

async fn dashboard_json(router: &Router, path: &str) -> Value {
    let response = router
        .clone()
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap()
}

async fn request_drain(
    router: &Router,
    method: &str,
    origin: &str,
    body: &str,
) -> axum::response::Response {
    router
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri("/api/v1/drain")
                .header("host", "127.0.0.1:8000")
                .header("origin", origin)
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn drain_at_idle_exits_without_waiting_for_a_poll() {
    let fixture = Fixture::new(vec![]);
    step(0).await;
    let reads = fixture.tracker.0.lock().unwrap().reads;
    fixture.drain.request();
    fixture.drain.request();
    timeout(Duration::from_millis(10), fixture.task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fixture.tracker.0.lock().unwrap().reads, reads);
}

#[tokio::test(start_paused = true)]
async fn drain_finishes_active_turns_and_preserves_due_retries() {
    let (mut fixture, router) = Fixture::concurrent(
        vec![ticket("retry", 1), ticket("a", 2), ticket("b", 3)],
        "  max_concurrent_agents: 2",
    );
    let mut active = Vec::new();
    for _ in 0..2 {
        let launch = fixture.launch().await;
        if launch.run.ticket.id == "retry" {
            launch.finish.send(Outcome::Completed).unwrap();
        } else {
            active.push(launch);
        }
    }
    step(100).await;
    active.push(fixture.launch().await);
    {
        let mut tracker = fixture.tracker.0.lock().unwrap();
        tracker.tickets.push(ticket("new", 4));
    }
    fixture.drain.request();
    step(0).await;
    assert_eq!(
        dashboard_json(&router, "/api/v1/state").await["draining"],
        true
    );
    let first = active.pop().unwrap();
    let (reply, result) = oneshot::channel();
    first
        .events
        .send(SessionEvent::TurnCompleted {
            key: first.run.key,
            reply,
        })
        .unwrap();
    assert_eq!(result.await.unwrap(), Ok(TurnDecision::Finish));
    assert!(!*first.stop.borrow());
    first.finish.send(Outcome::Completed).unwrap();
    step(2000).await;
    assert!(fixture.launches.try_recv().is_err());
    let last = active.pop().unwrap();
    assert!(!*last.stop.borrow());
    assert!(!fixture.task.is_finished());
    last.finish.send(Outcome::Completed).unwrap();
    let recovery = fixture.recovery_file();
    timeout(Duration::from_millis(10), fixture.task)
        .await
        .unwrap()
        .unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(recovery).unwrap()).unwrap();
    let retries = saved["retries"].as_array().unwrap();
    assert_eq!(retries.len(), 3);
    assert!(
        retries
            .iter()
            .any(|entry| entry["ticket"]["id"] == "retry" && entry["reason"] == "continuation")
    );
    let state = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(state["counts"]["running"], 0);
    assert_eq!(state["counts"]["retrying"], 3);
}

#[tokio::test(start_paused = true)]
async fn immediate_shutdown_interrupts_a_drain_and_persists_recovery() {
    let mut fixture = Fixture::new(vec![ticket("first", 1)]);
    let mut launch = fixture.launch().await;
    fixture.drain.request();
    step(0).await;
    assert!(!*launch.stop.borrow());
    fixture.shutdown.send(true).unwrap();
    launch.stop.wait_for(|requested| *requested).await.unwrap();
    launch.finish.send(Outcome::Cancelled).unwrap();
    let recovery = fixture.recovery_file();
    timeout(Duration::from_millis(10), fixture.task)
        .await
        .unwrap()
        .unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(recovery).unwrap()).unwrap();
    assert_eq!(saved["retries"][0]["ticket"]["id"], "first");
    assert_eq!(saved["retries"][0]["reason"], "attempt_interrupted");
}

#[tokio::test(start_paused = true)]
async fn drain_still_stops_stalled_and_withdrawn_attempts() {
    for stalled in [true, false] {
        let mut fixture =
            Fixture::with_stall_timeout(vec![ticket("first", 1)], stalled.then_some(200));
        let mut launch = fixture.launch().await;
        fixture.drain.request();
        if !stalled {
            fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
        }
        step(300).await;
        timeout(
            Duration::from_secs(1),
            launch.stop.wait_for(|requested| *requested),
        )
        .await
        .unwrap()
        .unwrap();
        launch.finish.send(Outcome::Cancelled).unwrap();
        let recovery = fixture.recovery_file();
        timeout(Duration::from_secs(2), fixture.task)
            .await
            .unwrap()
            .unwrap();
        if stalled {
            let saved: Value = serde_json::from_slice(&std::fs::read(recovery).unwrap()).unwrap();
            assert_eq!(saved["retries"][0]["reason"], "agent_stalled");
        } else {
            assert!(!launch.run.cwd.exists());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn dashboard_drain_applies_method_origin_and_body_checks_and_accepts_at_idle() {
    let (fixture, router) = Fixture::concurrent(vec![], "  max_concurrent_agents: 1");
    let local = "http://127.0.0.1:8000";
    for (method, origin, body, expected) in [
        ("GET", local, "", 405),
        ("OPTIONS", local, "", 405),
        ("POST", "http://127.0.0.1:9000", "", 403),
        ("POST", "https://example.test", "", 403),
        ("POST", local, "[]", 400),
        ("POST", local, "{", 400),
        ("POST", local, r#"{"force":true}"#, 400),
    ] {
        let response = request_drain(&router, method, origin, body).await;
        assert_eq!(response.status(), expected);
        if expected == 405 {
            assert_eq!(response.headers()["allow"], "POST");
        }
    }
    let huge = " ".repeat(1025);
    assert_eq!(
        request_drain(&router, "POST", local, &huge).await.status(),
        400
    );
    assert_eq!(
        dashboard_json(&router, "/api/v1/state").await["draining"],
        false
    );
    let response = request_drain(&router, "POST", local, "").await;
    assert_eq!(response.status(), 202);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let body: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
    assert_eq!(body, json!({"draining": true, "active_attempts": 0}));
    timeout(Duration::from_millis(10), fixture.task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test(start_paused = true)]
async fn dashboard_drain_reports_active_count_and_streams_the_transition() {
    let (mut fixture, router) =
        Fixture::concurrent(vec![ticket("first", 1)], "  max_concurrent_agents: 1");
    let launch = fixture.launch().await;
    step(0).await;
    let mut stream = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .into_body()
        .into_data_stream();
    let initial = stream.next().await.unwrap().unwrap();
    assert!(String::from_utf8_lossy(&initial).contains(r#""draining":false"#));

    for body in ["{}", ""] {
        let response = request_drain(&router, "POST", "http://127.0.0.1:8000", body).await;
        assert_eq!(response.status(), 202);
        let body: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
        assert_eq!(body, json!({"draining": true, "active_attempts": 1}));
    }
    let updated = stream.next().await.unwrap().unwrap();
    assert!(String::from_utf8_lossy(&updated).contains(r#""draining":true"#));
    assert!(!*launch.stop.borrow());
    launch.finish.send(Outcome::Completed).unwrap();
    timeout(Duration::from_millis(10), fixture.task)
        .await
        .unwrap()
        .unwrap();
}

const CI_RUN: &str = "https://github.com/test/project/actions/runs/50";

fn review_target() -> ReviewTarget {
    ReviewTarget {
        number: 42,
        pull_url: "https://github.com/test/project/pull/42".into(),
        commit: "a".repeat(40),
    }
}

fn review_check(outcome: ReviewOutcome, ci: Option<(CiStatus, Option<&str>)>) -> ReviewCheck {
    ReviewCheck {
        outcome,
        ci: ci.map(|(status, run_url)| CiObservation {
            status,
            observed_at: time::OffsetDateTime::now_utc(),
            run_url: run_url.map(str::to_owned),
        }),
    }
}

fn review_fixture(
    tickets: Vec<Ticket>,
    checks: impl IntoIterator<Item = ReviewCheck>,
) -> (Fixture, Router, Arc<Mutex<VecDeque<ReviewCheck>>>) {
    configured_review_fixture(tickets, checks, "")
}

fn configured_review_fixture(
    tickets: Vec<Ticket>,
    checks: impl IntoIterator<Item = ReviewCheck>,
    automatic: &str,
) -> (Fixture, Router, Arc<Mutex<VecDeque<ReviewCheck>>>) {
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let content = std::fs::read_to_string(&path).unwrap().replacen(
        "\nagent:",
        "\ngithub_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\nagent:",
        1,
    );
    let content = content.replace(
        "workflow: nix.yml",
        &format!("workflow: nix.yml{automatic}"),
    );
    std::fs::write(&path, content).unwrap();
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = tickets;
    start_review_fixture(temp, workspaces, tracker, checks)
}

fn start_review_fixture(
    temp: tempfile::TempDir,
    workspaces: Workspaces,
    tracker: FakeTracker,
    checks: impl IntoIterator<Item = ReviewCheck>,
) -> (Fixture, Router, Arc<Mutex<VecDeque<ReviewCheck>>>) {
    let path = temp.path().join("WORKFLOW.md");
    let (sender, launches) = mpsc::unbounded_channel();
    let checks = Arc::new(Mutex::new(checks.into_iter().collect()));
    let review = FakeReview {
        tracker: tracker.clone(),
        checks: checks.clone(),
        base_syncs: Arc::default(),
        ready: Arc::default(),
    };
    let mut runner = Orchestrator::from_workflow(path, move |workflow| {
        let settings = &workflow.settings.workspace;
        Ok((
            Workspaces::new(&settings.root, &settings.source).unwrap(),
            review.tracker.clone(),
            FakeAgent {
                launches: sender.clone(),
                announce_session: false,
                review: Some(review.clone()),
            },
        ))
    })
    .unwrap();
    let router = runner.enable_dashboard().router();
    (
        Fixture::spawn(temp, workspaces, tracker, launches, runner),
        router,
        checks,
    )
}

async fn track_published(launch: Launch) {
    let target = review_target();
    launch
        .events
        .send(SessionEvent::ReviewObserved {
            key: launch.run.key,
            observation: target.observation(true, None),
        })
        .unwrap();
    launch
        .events
        .send(SessionEvent::TrackReview {
            key: launch.run.key,
            target,
        })
        .unwrap();
    launch
        .finish
        .send(Outcome::Transient("review_handoff_pending"))
        .unwrap();
    step(0).await;
}

#[tokio::test(start_paused = true)]
async fn drain_preserves_a_ci_followup_that_becomes_due() {
    let (mut fixture, dashboard, checks) = review_fixture(
        vec![ticket("first", 1), ticket("second", 2)],
        [review_check(ReviewOutcome::Waiting, None)],
    );
    track_published(fixture.launch().await).await;
    step(100).await;
    let active = fixture.launch().await;
    fixture.drain.request();
    step(30_000).await;
    assert_eq!(checks.lock().unwrap().len(), 1);
    active.finish.send(Outcome::Completed).unwrap();
    timeout(Duration::from_millis(10), fixture.task)
        .await
        .unwrap()
        .unwrap();
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["reason"], "ci_waiting");
    let recovery = fixture
        ._temp
        .path()
        .join("workspaces")
        .read_dir()
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".meloetta-recovery-")
        })
        .unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(recovery).unwrap()).unwrap();
    assert!(saved["retries"].as_array().unwrap().iter().any(|entry| {
        entry["ticket"]["id"] == "first" && entry["review"]["target"]["commit"] == "a".repeat(40)
    }));
}

#[tokio::test(start_paused = true)]
async fn dashboard_rechecks_open_and_unavailable_pulls_until_closed() {
    let (mut fixture, dashboard, _) = review_fixture(
        vec![ticket("first", 1)],
        [review_check(ReviewOutcome::Ready, None)],
    );
    track_published(fixture.launch().await).await;
    step(30_000).await;
    for status in [Ok(false), Err("unavailable".into()), Ok(true)] {
        let closed = status == Ok(true);
        fixture.tracker.0.lock().unwrap().pull_closed = Some(status);
        step(100).await;
        let state = dashboard_json(&dashboard, "/api/v1/state").await;
        if closed {
            assert_eq!(state["issues"], json!([]));
        } else {
            assert_eq!(state["issues"][0]["last_result"]["event"], "review_ready");
        }
    }
    let saved: Value =
        serde_json::from_slice(&std::fs::read(observability_file(&fixture)).unwrap()).unwrap();
    assert_eq!(saved["recent_results"], json!([]));
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restored_terminal_review_disappears_without_losing_metrics() {
    for closed_pull in [false, true] {
        let (mut fixture, dashboard, _) = review_fixture(
            vec![ticket("first", 1)],
            [review_check(ReviewOutcome::Ready, None)],
        );
        let launch = fixture.launch().await;
        launch
            .events
            .send(SessionEvent::Metrics {
                key: launch.run.key,
                usage: TokenUsage {
                    input_tokens: Some(11),
                    output_tokens: Some(4),
                    total_tokens: Some(15),
                },
                rate_limits: None,
            })
            .unwrap();
        track_published(launch).await;
        step(30_000).await;
        let before = dashboard_json(&dashboard, "/api/v1/state").await;
        assert_eq!(before["issues"][0]["last_result"]["event"], "review_ready");
        assert_eq!(before["agent_totals"]["total_tokens"], 15);
        fixture.shutdown.send(true).unwrap();
        fixture.task.await.unwrap();
        if closed_pull {
            fixture.tracker.0.lock().unwrap().pull_closed = Some(Ok(true));
        } else {
            fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
        }
        let (fixture, dashboard, _) =
            start_review_fixture(fixture._temp, fixture.workspaces, fixture.tracker, []);
        step(0).await;
        let after = dashboard_json(&dashboard, "/api/v1/state").await;
        assert_eq!(after["issues"], json!([]));
        assert_eq!(after["metrics_by_agent"], before["metrics_by_agent"]);
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn ci_waits_and_hands_off_while_another_ticket_runs() {
    let (mut fixture, dashboard, checks) = review_fixture(
        vec![ticket("first", 1), ticket("second", 2)],
        [
            review_check(ReviewOutcome::Waiting, Some((CiStatus::Pending, None))),
            review_check(
                ReviewOutcome::Waiting,
                Some((CiStatus::Pending, Some(CI_RUN))),
            ),
            review_check(
                ReviewOutcome::Ready,
                Some((CiStatus::Success, Some(CI_RUN))),
            ),
        ],
    );
    let first = fixture.launch().await;
    let copy = first.run.cwd.clone();
    track_published(first).await;
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    step(29_899).await;
    assert_eq!(checks.lock().unwrap().len(), 3);
    step(1).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"][0]["issue_id"], "second");
    assert_eq!(state["retrying"][0]["reason"], "ci_waiting");
    assert!(state["retrying"][0]["agent_kind"].is_null());
    assert_eq!(state["retrying"][0]["review"]["ci"]["status"], "pending");
    assert!(state["retrying"][0]["review"]["ci"]["run_url"].is_null());
    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["review"]["ci"]["run_url"], CI_RUN);
    assert!(
        row["review"]["ci"]["observed_at"]
            .as_str()
            .unwrap()
            .ends_with('Z')
    );
    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["last_result"]["event"], "review_ready");
    assert_eq!(row["review"]["ci"]["status"], "success");
    assert_eq!(row["review"]["awaiting_review"], false);
    assert!(row["retry"].is_null());
    second.finish.send(Outcome::Permanent("test")).unwrap();
    step(90_000).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(copy.exists());
    assert!(checks.lock().unwrap().is_empty());
    assert_eq!(fixture.tracker.0.lock().unwrap().tickets[0].state, "open");
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn temporary_ci_error_keeps_the_observation_and_failure_resumes_with_run() {
    let (mut fixture, dashboard, _) = review_fixture(
        vec![ticket("first", 1)],
        [
            review_check(
                ReviewOutcome::Waiting,
                Some((CiStatus::Pending, Some(CI_RUN))),
            ),
            review_check(ReviewOutcome::Unavailable, None),
            review_check(
                ReviewOutcome::Failed,
                Some((CiStatus::Failed, Some(CI_RUN))),
            ),
        ],
    );
    let first = fixture.launch().await;
    let copy = first.run.cwd.clone();
    track_published(first).await;
    step(30_000).await;
    let previous = dashboard_json(&dashboard, "/api/v1/first").await;
    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["review"]["ci"], previous["review"]["ci"]);
    assert_eq!(row["retry"]["reason"], "ci_check_unavailable");
    assert!(fixture.launches.try_recv().is_err());
    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["review"]["ci"]["status"], "failed");
    assert_eq!(row["retry"]["reason"], "ci_failed");
    step(9_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.cwd, copy);
    assert!(second.run.prompt.contains(&review_target().commit));
    assert!(second.run.prompt.contains(CI_RUN));
    second.finish.send(Outcome::Permanent("test")).unwrap();
    step(90_000).await;
    assert!(fixture.launches.try_recv().is_err());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn merge_conflict_resumes_codex_after_base_sync_and_backoff() {
    assert_merge_recovery(AgentKind::Codex).await;
}

#[tokio::test(start_paused = true)]
async fn merge_conflict_resumes_antigravity_after_base_sync_and_backoff() {
    assert_merge_recovery(AgentKind::Antigravity).await;
}

#[tokio::test(start_paused = true)]
async fn ready_pull_conflict_reactivates_only_the_remaining_pull() {
    let (mut fixture, _, _) = review_fixture(vec![ticket("first", 1), ticket("second", 2)], []);
    let first = fixture.launch().await;
    let first_copy = first.run.cwd.clone();
    fixture.tracker.0.lock().unwrap().tickets[0].labels.clear();
    first.finish.send(Outcome::ReviewReady).unwrap();
    step(100).await;
    let second = fixture.launch().await;
    let second_copy = second.run.cwd.clone();
    fixture.tracker.0.lock().unwrap().tickets[1].labels.clear();
    second.finish.send(Outcome::ReviewReady).unwrap();
    step(0).await;

    let mut first_target = review_target();
    first_target.number = 41;
    let review = FakeReview {
        tracker: fixture.tracker.clone(),
        checks: Arc::new(Mutex::new(VecDeque::from([
            review_check(ReviewOutcome::Waiting, Some((CiStatus::Pending, None))),
            review_check(
                ReviewOutcome::Ready,
                Some((CiStatus::Success, Some(CI_RUN))),
            ),
        ]))),
        base_syncs: Arc::default(),
        ready: Arc::new(Mutex::new(vec![
            ("first".into(), first_target, ReviewOutcome::Withdrawn),
            ("second".into(), review_target(), ReviewOutcome::Waiting),
        ])),
    };
    let (mut fixture, _) = fixture.reboot(|_| {}, Some(review.clone())).await;
    step(0).await;
    assert!(fixture.launches.try_recv().is_err());
    {
        let mut state = fixture.tracker.0.lock().unwrap();
        state.tickets[0].state = "closed".into();
        state.tickets[1].dispatchable = false;
    }
    {
        let mut ready = review.ready.lock().unwrap();
        ready.remove(0);
        ready[0].2 = ReviewOutcome::Conflicting(MergeConflict {
            base: "main".into(),
            base_sha: "b".repeat(40),
        });
    }

    step(30_000).await;
    assert_eq!(*review.base_syncs.lock().unwrap(), 0);
    assert!(fixture.launches.try_recv().is_err());
    fixture.tracker.0.lock().unwrap().tickets[1].dispatchable = true;
    step(30_000).await;
    assert_eq!(*review.base_syncs.lock().unwrap(), 1);
    assert!(fixture.launches.try_recv().is_err());
    assert!(
        fixture.tracker.0.lock().unwrap().tickets[1]
            .labels
            .is_empty()
    );

    let (mut fixture_after_failure, _) = fixture.reboot(|_| {}, Some(review.clone())).await;
    step(0).await;
    step(30_000).await;
    assert_eq!(*review.base_syncs.lock().unwrap(), 2);
    assert!(fixture_after_failure.launches.try_recv().is_err());
    step(10_000).await;
    let resumed = fixture_after_failure.launch().await;
    assert_eq!(resumed.run.ticket.identifier, "second");
    assert_eq!(resumed.run.cwd, second_copy);
    assert_ne!(resumed.run.cwd, first_copy);
    assert!(resumed.run.prompt.contains("refs/remotes/meloetta/main"));
    let mut corrected = review_target();
    corrected.commit = "c".repeat(40);
    resumed
        .events
        .send(SessionEvent::TrackReview {
            key: resumed.run.key,
            target: corrected,
        })
        .unwrap();
    resumed
        .finish
        .send(Outcome::Transient("review_handoff_pending"))
        .unwrap();
    step(0).await;
    step(30_000).await;
    assert_eq!(
        fixture_after_failure.tracker.0.lock().unwrap().tickets[1].labels,
        ["meloetta"]
    );
    assert!(fixture_after_failure.launches.try_recv().is_err());
    step(30_000).await;
    assert!(
        fixture_after_failure.tracker.0.lock().unwrap().tickets[1]
            .labels
            .is_empty()
    );
    assert!(fixture_after_failure.launches.try_recv().is_err());
    fixture_after_failure.stop().await;
}

async fn assert_merge_recovery(kind: AgentKind) {
    let conflict = ReviewOutcome::Conflicting(MergeConflict {
        base: "main".into(),
        base_sha: "b".repeat(40),
    });
    let (mut fixture, dashboard, checks) = review_fixture(
        vec![ticket("first", 1)],
        [
            review_check(ReviewOutcome::Waiting, None),
            review_check(conflict.clone(), None),
            review_check(conflict, None),
        ],
    );
    let first = fixture.launch().await;
    let copy = first.run.cwd.clone();
    track_published(first).await;
    let workflow_path = fixture._temp.path().join("WORKFLOW.md");
    let workflow = std::fs::read_to_string(&workflow_path).unwrap();
    let configured_kind = serde_json::to_string(&kind).unwrap();
    std::fs::write(
        &workflow_path,
        workflow.replace("agent:\n", &format!("agent:\n  kind: {configured_kind}\n")),
    )
    .unwrap();

    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["retry"]["reason"], "ci_waiting");
    assert!(fixture.launches.try_recv().is_err());
    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["retry"]["reason"], "pr_merge_conflict");
    assert_eq!(row["last_result"]["event"], "pr_merge_conflict");
    assert_eq!(row["review"]["awaiting_review"], true);
    assert!(
        row["activity"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| { step["summary"] == "Conflit de fusion avec la branche de base" })
    );
    step(29_999).await;
    assert_eq!(checks.lock().unwrap().len(), 1);
    assert!(fixture.launches.try_recv().is_err());

    step(1).await;
    assert!(checks.lock().unwrap().is_empty());
    step(9_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.cwd, copy);
    assert_eq!(resumed.run.agent_kind, kind);
    let prompt = &resumed.run.prompt;
    for instruction in [
        "refs/remotes/meloetta/main",
        "stratégie du workflow",
        "des deux côtés",
        "vérifications du workflow",
        "même PR",
    ] {
        assert!(prompt.contains(instruction), "{prompt}");
    }
    assert!(
        !prompt.contains("Reprends à l’étape de publication"),
        "{prompt}"
    );
    resumed.finish.send(Outcome::Permanent("test")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn changed_publication_leaves_ci_watch_and_uses_existing_recovery() {
    let (mut fixture, dashboard, _) = review_fixture(
        vec![ticket("first", 1)],
        [review_check(ReviewOutcome::Changed, None)],
    );
    let first = fixture.launch().await;
    track_published(first).await;
    step(30_000).await;
    let row = dashboard_json(&dashboard, "/api/v1/first").await;
    assert_eq!(row["retry"]["reason"], "review_publication_changed");
    assert_eq!(row["review"]["awaiting_review"], false);
    assert_eq!(
        fixture.tracker.0.lock().unwrap().tickets[0].labels,
        ["meloetta"]
    );
    step(10_000).await;
    let second = fixture.launch().await;
    assert!(second.run.prompt.contains("github_review_feedback"));
    second.finish.send(Outcome::Permanent("test")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn ci_watch_stops_when_routing_is_withdrawn_or_review_configuration_changes() {
    for changed_config in [false, true] {
        let (mut fixture, dashboard, _) = review_fixture(vec![ticket("first", 1)], []);
        let first = fixture.launch().await;
        track_published(first).await;
        if changed_config {
            let content = std::fs::read_to_string(fixture.workflow_path()).unwrap();
            fixture.replace_workflow(&content.replace("nix.yml", "other.yml"));
            step(100).await;
            let row = dashboard_json(&dashboard, "/api/v1/first").await;
            assert_eq!(row["retry"]["reason"], "review_configuration_changed");
            step(29_900).await;
            fixture
                .launch()
                .await
                .finish
                .send(Outcome::Permanent("test"))
                .unwrap();
        } else {
            fixture.tracker.0.lock().unwrap().tickets[0].labels.clear();
            step(30_000).await;
            let row = dashboard_json(&dashboard, "/api/v1/first").await;
            assert!(row["retry"].is_null());
            assert_eq!(row["review"]["awaiting_review"], false);
            assert!(fixture.launches.try_recv().is_err());
        }
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn dashboard_shows_attempt_retry_ci_and_failure_with_safe_reasons() {
    let (temp, workspaces, workflow) = workspace_fixture(100, 1);
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![Ticket {
        url: Some("https://github.com/test/project/issues/1?credential=fixture-secret".into()),
        description: Some("private prompt text".into()),
        ..ticket("GH-1", 1)
    }];
    let (launches, pending) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches,
            announce_session: true,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, pending, runner);
    let launch = fixture.launch().await;
    let observe = |launch: &Launch, commit: &str, ci| {
        launch
            .events
            .send(SessionEvent::ReviewObserved {
                key: launch.run.key,
                observation: ReviewObservation {
                    pull_url: "https://github.com/test/project/pull/42".into(),
                    commit: commit.repeat(40),
                    awaiting_review: true,
                    ci,
                },
            })
            .unwrap();
    };
    observe(
        &launch,
        "a",
        Some(CiObservation {
            status: CiStatus::Pending,
            observed_at: time::OffsetDateTime::now_utc(),
            run_url: None,
        }),
    );
    launch
        .events
        .send(SessionEvent::Metrics {
            key: launch.run.key,
            usage: TokenUsage {
                total_tokens: Some(12),
                ..TokenUsage::default()
            },
            rate_limits: json!({"raw": "fixture-secret"}).as_object().cloned(),
        })
        .unwrap();
    step(1000).await;
    let active = dashboard_json(&router, "/api/v1/state").await;
    let row = &active["running"][0];
    assert_eq!(row["issue_identifier"], "GH-1");
    assert_eq!(row["issue_url"], "https://github.com/test/project/issues/1");
    assert_eq!(row["turn_count"], 1);
    assert_eq!(
        row["review"]["pull_url"],
        "https://github.com/test/project/pull/42"
    );
    assert_eq!(row["review"]["ci"]["status"], "pending");
    for date in [
        &row["review"]["ci"]["observed_at"],
        &row["last_event"]["at"],
    ] {
        assert!(meloetta::tracker::parse_date(date.as_str().unwrap()).is_some());
    }
    assert_eq!(active["codex_totals"]["total_tokens"], 12);
    assert!(active["codex_totals"]["seconds_running"].as_f64().unwrap() >= 1.0);
    assert!(!active.to_string().contains("fixture-secret"));
    assert!(!active.to_string().contains("private prompt text"));
    launch
        .finish
        .send(Outcome::Transient("review_handoff_pending"))
        .unwrap();
    step(0).await;

    let waiting = dashboard_json(&router, "/api/v1/GH-1").await;
    assert_eq!(waiting["retry"]["reason"], "review_handoff_pending");
    assert_eq!(waiting["retry"]["delay_ms"], 10_000);
    assert_eq!(waiting["review"]["awaiting_review"], true);
    assert_eq!(waiting["review"]["ci"], row["review"]["ci"]);
    assert!(waiting["running"].is_null());

    step(10_000).await;
    let retry = fixture.launch().await;
    observe(&retry, "b", None);
    retry
        .finish
        .send(Outcome::Permanent("agent_turn_failed"))
        .unwrap();
    step(0).await;
    let failed = dashboard_json(&router, "/api/v1/GH-1").await;
    assert!(failed["retry"].is_null());
    assert_eq!(failed["review"]["commit"], "b".repeat(40));
    assert!(failed["review"]["ci"].is_null());
    assert_eq!(failed["last_result"]["event"], "failed");
    assert_eq!(failed["last_result"]["reason"], "agent_turn_failed");
    assert!(meloetta::tracker::parse_date(failed["last_result"]["at"].as_str().unwrap()).is_some());
    fixture.stop().await;
}

#[derive(Clone, Default)]
struct LogCapture(Arc<Mutex<Vec<u8>>>);

impl LogCapture {
    fn events(&self, issue_id: &str) -> Vec<Value> {
        let raw = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        raw.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|entry| entry["fields"]["issue_id"] == issue_id)
            .collect()
    }
}

impl Write for LogCapture {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn capture_logs() -> &'static LogCapture {
    static CAPTURE: OnceLock<LogCapture> = OnceLock::new();
    CAPTURE.get_or_init(|| {
        let capture = LogCapture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
        capture
    })
}

#[tokio::test(start_paused = true)]
async fn session_metrics_aggregate_tokens_runtime_and_rate_limits() {
    let capture = capture_logs();
    let issue = "metrics-fixture";
    let mut fixture = Fixture::new(vec![ticket(issue, 1)]);
    let first = fixture.launch().await;
    let first_key = first.run.key;
    let first_events = first.events.clone();
    let send_usage = |launch: &Launch, input, output, total, limit: Option<Value>| {
        launch
            .events
            .send(SessionEvent::Metrics {
                key: launch.run.key,
                usage: TokenUsage {
                    input_tokens: input,
                    output_tokens: output,
                    total_tokens: total,
                },
                rate_limits: limit.map(|value| value.as_object().unwrap().clone()),
            })
            .unwrap();
    };
    let old_limit = json!({"primary":{"usedPercent":10}});
    let new_limit = json!({"primary":{"usedPercent":20}});
    send_usage(&first, Some(12), Some(3), Some(15), None);
    send_usage(&first, Some(12), Some(3), Some(15), Some(old_limit.clone()));
    send_usage(&first, Some(8), None, Some(10), None);
    first_events
        .send(SessionEvent::Started {
            key: first_key,
            session_id: "second-turn".into(),
        })
        .unwrap();
    send_usage(&first, Some(15), None, Some(18), None);
    step(0).await;
    step(2000).await;
    let first_finished_at = Instant::now();
    first.finish.send(Outcome::Completed).unwrap();
    step(0).await;
    step(1000).await;

    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, issue);
    first_events
        .send(SessionEvent::Metrics {
            key: first_key,
            usage: TokenUsage {
                input_tokens: Some(99),
                ..TokenUsage::default()
            },
            rate_limits: Some(
                json!({"primary":{"usedPercent":99}})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        })
        .unwrap();
    first_events
        .send(SessionEvent::Finished {
            key: first_key,
            outcome: Outcome::Completed,
            finished_at: first_finished_at,
        })
        .unwrap();
    step(1000).await;
    send_usage(&second, Some(4), Some(1), Some(5), Some(new_limit.clone()));
    send_usage(&second, None, Some(2), None, None);
    step(0).await;
    step(2000).await;
    fixture.shutdown.send(true).unwrap();
    step(0).await;
    assert!(*second.stop.borrow());
    second.finish.send(Outcome::Cancelled).unwrap();
    fixture.stop().await;

    let fields: Vec<Value> = String::from_utf8(capture.0.lock().unwrap().clone())
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["fields"].clone())
        .filter(|fields| fields["issue_id"] == issue)
        .collect();
    let metrics: Vec<_> = fields
        .iter()
        .filter(|event| event["event"] == "session_metrics")
        .collect();
    assert_eq!(metrics.len(), 8);
    for (event, (input, output, total, seconds)) in metrics.iter().zip([
        (12, 3, 15, 0.0),
        (12, 3, 15, 0.0),
        (12, 3, 15, 0.0),
        (15, 3, 18, 0.0),
        (15, 3, 18, 2.0),
        (19, 4, 23, 3.0),
        (19, 5, 23, 3.0),
        (19, 5, 23, 5.0),
    ]) {
        assert_eq!(event["input_tokens"], input);
        assert_eq!(event["output_tokens"], output);
        assert_eq!(event["total_tokens"], total);
        assert_eq!(event["seconds_running"], seconds);
        assert_eq!(event["issue_identifier"], issue);
    }
    assert_eq!(metrics[3]["session_id"], "second-turn");
    assert!(metrics.iter().all(|event| event["agent_kind"] == "codex"));
    assert_eq!(metrics[4]["rate_limits"], old_limit.to_string());
    assert_eq!(metrics[7]["rate_limits"], new_limit.to_string());
    let finished: Vec<_> = fields
        .iter()
        .filter(|event| event["event"] == "attempt_finished")
        .collect();
    assert_eq!(finished.len(), 2);
    assert_eq!(finished[0]["duration_seconds"], 2.0);
    assert_eq!(finished[1]["duration_seconds"], 3.0);
    assert_eq!(finished[1]["outcome"], "Cancelled");
}

#[tokio::test(start_paused = true)]
async fn dashboard_and_logs_attribute_metrics_across_quota_fallback() {
    use futures_util::StreamExt;

    let capture = capture_logs();
    let issue = "multi-agent-metrics";
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.fallback = vec![AgentKind::Antigravity];
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket(issue, 1)];
    let (launches, pending) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches,
            announce_session: true,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, pending, runner);
    let first = fixture.launch().await;
    first
        .events
        .send(SessionEvent::Metrics {
            key: first.run.key,
            usage: TokenUsage {
                input_tokens: Some(12),
                output_tokens: Some(3),
                total_tokens: Some(15),
            },
            rate_limits: None,
        })
        .unwrap();
    step(2_000).await;
    first.finish.send(Outcome::QuotaExhausted(None)).unwrap();
    let second = fixture.launch().await;
    assert_eq!(second.run.agent_kind, AgentKind::Antigravity);
    step(3_000).await;
    let active = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(active["running"][0]["seconds_running"], 3.0);
    assert!(active["running"][0]["tokens"].is_null());
    assert_eq!(active["agent_totals"]["seconds_running"], 5.0);
    assert_eq!(
        active["metrics_by_agent"]["antigravity"]["seconds_running"],
        3.0
    );

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/events")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let mut events = response.into_body().into_data_stream();
    let initial = events.next().await.unwrap().unwrap();
    assert!(
        std::str::from_utf8(&initial)
            .unwrap()
            .starts_with("event: state\n")
    );
    second
        .events
        .send(SessionEvent::Metrics {
            key: second.run.key,
            usage: TokenUsage {
                input_tokens: Some(17),
                output_tokens: Some(0),
                total_tokens: Some(17),
            },
            rate_limits: None,
        })
        .unwrap();
    step(0).await;
    let active = dashboard_json(&router, "/api/v1/state").await;
    let update = events.next().await.unwrap().unwrap();
    let update = std::str::from_utf8(&update).unwrap();
    let streamed: Value = serde_json::from_str(
        update
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap(),
    )
    .unwrap();
    for field in [
        "agent_totals",
        "metrics_by_agent",
        "running",
        "codex_totals",
    ] {
        assert_eq!(streamed[field], active[field]);
    }
    assert_eq!(
        active["agent_totals"],
        json!({
            "input_tokens":29, "output_tokens":3, "total_tokens":32, "seconds_running":5.0
        })
    );
    assert_eq!(
        active["metrics_by_agent"]["antigravity"],
        json!({
            "input_tokens":17, "output_tokens":0, "total_tokens":17, "seconds_running":3.0
        })
    );
    assert_eq!(active["metrics_by_agent"]["codex"], active["codex_totals"]);
    assert_eq!(active["codex_totals"]["seconds_running"], 2.0);
    assert_eq!(active["running"][0]["tokens"]["output_tokens"], 0);

    step(1_000).await;
    second.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(0).await;
    step(100).await;
    let ended = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(ended["agent_totals"]["seconds_running"], 6.0);
    assert_eq!(
        ended["metrics_by_agent"]["antigravity"]["seconds_running"],
        4.0
    );
    assert_eq!(ended["agent_totals"]["total_tokens"], 32);
    assert_eq!(ended["running"], json!([]));
    fixture.stop().await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let metrics: Vec<_> = logs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["fields"].clone())
        .filter(|fields| fields["issue_id"] == issue && fields["event"] == "session_metrics")
        .collect();
    assert_eq!(metrics.len(), 4);
    assert_eq!(metrics[1]["agent_kind"], "codex");
    assert_eq!(metrics[1]["seconds_running"], 2.0);
    assert_eq!(metrics[3]["agent_kind"], "antigravity");
    assert_eq!(metrics[3]["seconds_running"], 6.0);
    assert_eq!(metrics[3]["total_tokens"], 32);
}

#[tokio::test(start_paused = true)]
async fn concurrent_launches_use_reconciled_states_and_keep_one_attempt_per_ticket() {
    let logs = capture_logs();
    let first_ticket = ticket("first", 1);
    let waiting = ticket("waiting", 2);
    let other_ticket = Ticket {
        state: "queued".into(),
        ..ticket("concurrent-metrics", 3)
    };
    let (mut fixture, dashboard) = Fixture::concurrent(
        vec![first_ticket.clone(), first_ticket, waiting, other_ticket],
        "  max_concurrent_agents: 2\n  max_concurrent_agents_by_state: {' OPEN ': 1}",
    );
    let mut launches = [fixture.launch().await, fixture.launch().await];
    launches.sort_by_key(|launch| launch.run.key);
    let [first, other] = launches;
    assert_eq!(first.run.ticket.id, "first");
    assert_eq!(other.run.ticket.id, "concurrent-metrics");

    step(1000).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["counts"]["running"], 2);
    assert_eq!(state["running"][0]["issue_id"], "first");
    assert_eq!(state["running"][1]["issue_id"], "concurrent-metrics");
    assert_eq!(state["agent_totals"]["seconds_running"], 2.0);
    let detail = dashboard_json(&dashboard, "/api/v1/concurrent-metrics").await;
    assert_eq!(detail["running"]["issue_id"], "concurrent-metrics");
    assert!(fixture.launches.try_recv().is_err());

    {
        let mut tracker = fixture.tracker.0.lock().unwrap();
        tracker.fail_refresh_for = Some("first".into());
        tracker.tickets[0].state = " Queued ".into();
    }
    other.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(0).await;
    let events = logs.events("concurrent-metrics");
    let metrics = events
        .iter()
        .find(|entry| entry["fields"]["event"] == "session_metrics")
        .unwrap();
    assert_eq!(metrics["fields"]["seconds_running"], 2.0);
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(!*first.stop.borrow());
    assert_eq!(
        dashboard_json(&dashboard, "/api/v1/state").await["counts"]["running"],
        1,
    );

    fixture.tracker.0.lock().unwrap().fail_refresh_for = None;
    step(100).await;
    let next = fixture.launch().await;
    assert_eq!(next.run.ticket.id, "waiting");
    assert!(!*first.stop.borrow());
    first.finish.send(Outcome::Permanent("fixture")).unwrap();
    next.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn retries_wait_for_both_limits_while_other_tickets_stop_independently() {
    for (limits, initial_neighbor) in [
        ("  max_concurrent_agents: 2", "blocker"),
        (
            "  max_concurrent_agents: 3\n  max_concurrent_agents_by_state: {open: 1}",
            "survivor",
        ),
    ] {
        let survivor_ticket = Ticket {
            state: "queued".into(),
            ..ticket("survivor", 3)
        };
        let (mut fixture, dashboard) = Fixture::concurrent(
            vec![ticket("retry", 1), ticket("blocker", 2), survivor_ticket],
            limits,
        );
        let mut launches = [fixture.launch().await, fixture.launch().await];
        launches.sort_by_key(|launch| launch.run.key);
        let [first, neighbor] = launches;
        assert_eq!(first.run.ticket.id, "retry");
        assert_eq!(neighbor.run.ticket.id, initial_neighbor);
        first.finish.send(Outcome::Transient("fixture")).unwrap();
        step(0).await;
        step(100).await;
        let replacement = fixture.launch().await;
        let (blocker, survivor) = if initial_neighbor == "blocker" {
            (neighbor, replacement)
        } else {
            (replacement, neighbor)
        };
        assert_eq!(blocker.run.ticket.id, "blocker");
        assert_eq!(survivor.run.ticket.id, "survivor");

        step(9_900).await;
        let state = dashboard_json(&dashboard, "/api/v1/state").await;
        assert_eq!(state["counts"]["running"], 2);
        assert_eq!(state["counts"]["retrying"], 1);
        assert_eq!(state["retrying"][0]["issue_id"], "retry");
        assert_eq!(state["retrying"][0]["reason"], "slot_unavailable");
        assert!(fixture.launches.try_recv().is_err());

        fixture.tracker.0.lock().unwrap().tickets[1].state = "closed".into();
        let (reply, result) = oneshot::channel();
        survivor
            .events
            .send(SessionEvent::TurnCompleted {
                key: survivor.run.key,
                reply,
            })
            .unwrap();
        assert!(result.await.unwrap().is_ok());
        step(100).await;
        assert!(*blocker.stop.borrow());
        assert!(!*survivor.stop.borrow());
        assert!(blocker.run.cwd.exists());
        blocker.finish.send(Outcome::Cancelled).unwrap();
        step(100).await;
        assert!(!blocker.run.cwd.exists());
        assert!(survivor.run.cwd.exists());
        assert!(fixture.launches.try_recv().is_err());

        step(10_000).await;
        let retry = fixture.launch().await;
        assert_eq!(retry.run.ticket.id, "retry");
        assert_eq!(retry.run.cwd, first.run.cwd);
        assert_ne!(retry.run.key, first.run.key);
        first
            .events
            .send(SessionEvent::Finished {
                key: first.run.key,
                outcome: Outcome::Permanent("obsolete"),
                finished_at: Instant::now(),
            })
            .unwrap();
        step(100).await;
        let state = dashboard_json(&dashboard, "/api/v1/state").await;
        assert_eq!(state["counts"]["running"], 2);
        assert_eq!(state["counts"]["retrying"], 0);
        assert!(fixture.launches.try_recv().is_err());

        fixture.shutdown.send(true).unwrap();
        step(0).await;
        assert!(*retry.stop.borrow());
        assert!(*survivor.stop.borrow());
        retry.finish.send(Outcome::Cancelled).unwrap();
        step(0).await;
        assert!(!fixture.task.is_finished());
        survivor.finish.send(Outcome::Cancelled).unwrap();
        fixture.task.await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn reloading_lower_concurrency_waits_for_existing_sessions_to_finish() {
    let (mut fixture, _) = Fixture::with_reload(vec![
        ticket("first", 1),
        ticket("second", 2),
        ticket("third", 3),
    ]);
    let first = fixture.launch().await;
    let content = std::fs::read_to_string(fixture.workflow_path()).unwrap();
    fixture.replace_workflow(&content.replace(
        "max_concurrent_agents: 1",
        "max_concurrent_agents: 3\n  max_concurrent_agents_by_state: {open: 2}",
    ));
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    assert!(fixture.launches.try_recv().is_err());

    fixture.replace_workflow(&content);
    step(100).await;
    assert!(!*first.stop.borrow());
    assert!(!*second.stop.borrow());
    first.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());
    second.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(100).await;
    let third = fixture.launch().await;
    assert_eq!(third.run.ticket.id, "third");
    third.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn workflow_reload_applies_prompt_cadence_and_settings_to_new_attempts() {
    let mut first = ticket("first", 1);
    first.labels.push("updated".into());
    let mut second = ticket("second", 2);
    second.labels = vec!["updated".into()];
    let (mut fixture, _) = Fixture::with_reload(vec![first, second]);
    let first = fixture.launch().await;
    assert_eq!(first.run.prompt, "change first");
    assert_eq!(first.run.max_turns, 1);

    let content = std::fs::read_to_string(fixture.workflow_path()).unwrap();
    let updated = content
        .replace("/workspaces\n", "/updated\n")
        .replace("[meloetta]", "[updated]")
        .replace("interval_ms: 100", "interval_ms: 10")
        .replace("max_turns: 1", "max_turns: 3")
        .replace("max_retry_backoff_ms: 12000", "max_retry_backoff_ms: 50")
        .replace(
            "{{ issue.description }}",
            "updated {{ issue.identifier }} {{ attempt }}",
        );
    fixture.replace_workflow(&updated);
    step(100).await;
    assert!(!*first.stop.borrow());
    let refreshes = fixture.tracker.0.lock().unwrap().refreshes;
    step(10).await;
    assert_eq!(fixture.tracker.0.lock().unwrap().refreshes, refreshes + 1);

    first.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(10).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    assert_eq!(second.run.prompt, "updated second ");
    assert_eq!(second.run.max_turns, 3);
    assert_eq!(second.run.cwd, fixture._temp.path().join("updated/second"));
    second.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    step(49).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.prompt, "updated second 1");
    retry.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn workflow_reload_reconciles_origin_after_repository_and_root_change() {
    let (mut fixture, other) = Fixture::with_reload(vec![ticket("first", 1), ticket("running", 2)]);
    other.0.lock().unwrap().tickets = vec![ticket("other", 1)];
    let first = fixture.launch().await;
    first.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    step(100).await;
    let running = fixture.launch().await;
    let content = std::fs::read_to_string(fixture.workflow_path()).unwrap();
    fixture.replace_workflow(
        &content
            .replace("test/project", "test/other")
            .replace("/workspaces\n", "/other\n"),
    );
    fixture.tracker.0.lock().unwrap().tickets[1].state = "closed".into();
    step(100).await;
    assert!(*running.stop.borrow());
    running.finish.send(Outcome::Cancelled).unwrap();
    step(0).await;
    assert!(!running.run.cwd.exists());

    step(100).await;
    let next = fixture.launch().await;
    assert_eq!(next.run.ticket.id, "other");
    assert_eq!(next.run.cwd, fixture._temp.path().join("other/other"));
    next.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(10_000).await;
    assert!(fixture.launches.try_recv().is_err());
    assert_eq!(other.0.lock().unwrap().refreshes, 0);
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn workflow_reload_suspends_dispatch_but_reconciles_until_original_file_returns() {
    let log = tempfile::NamedTempFile::new().unwrap();
    let _subscriber = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .json()
            .with_writer(Arc::new(log.reopen().unwrap()))
            .finish(),
    );
    let (mut fixture, _) = Fixture::with_reload(vec![ticket("first", 1), ticket("second", 2)]);
    let first = fixture.launch().await;
    let content = std::fs::read_to_string(fixture.workflow_path()).unwrap();

    fixture.replace_workflow(&content.replace("kind: github", "kind: unsupported"));
    fixture.tracker.0.lock().unwrap().on_refresh = Some(Withdrawal::Terminal);
    step(100).await;
    assert!(*first.stop.borrow());
    first.finish.send(Outcome::Cancelled).unwrap();
    step(100).await;
    assert!(!first.run.cwd.exists());
    assert!(fixture.launches.try_recv().is_err());
    assert!(!fixture.workspaces.path(&ticket("second", 2)).exists());
    let errors = std::fs::read_to_string(log.path()).unwrap();
    assert!(errors.contains("workflow_reload_failed"));
    assert!(errors.contains("expected GitHub tracker"));

    std::fs::remove_file(fixture.workflow_path()).unwrap();
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(
        std::fs::read_to_string(log.path())
            .unwrap()
            .contains("cannot read workflow")
    );

    fixture.replace_workflow(&content);
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    second.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn workflow_reload_checks_retry_when_due_and_keeps_it_during_validation_failure() {
    let (mut fixture, _) = Fixture::with_reload(vec![ticket("first", 1)]);
    let first = fixture.launch().await;
    first.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    let content = std::fs::read_to_string(fixture.workflow_path()).unwrap();
    fixture.replace_workflow(&content.replace("/source\n", "/missing-source\n"));
    step(10_000).await;
    assert!(fixture.launches.try_recv().is_err());
    assert_eq!(fixture.tracker.0.lock().unwrap().refreshes, 0);

    fixture.replace_workflow(&content.replace("{{ issue.description }}", "retry {{ attempt }}"));
    step(100).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.prompt, "retry 1");
    assert_eq!(retry.run.cwd, first.run.cwd);
    retry.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn stall_from_launch_retries_only_after_the_worker_finishes() {
    let mut fixture = Fixture::with_stall_timeout(vec![ticket("first", 1)], Some(200));
    let first = fixture.launch().await;
    std::fs::write(first.run.cwd.join("sample.txt"), "kept").unwrap();

    step(200).await;
    assert!(!*first.stop.borrow());
    step(100).await;
    assert!(*first.stop.borrow());
    step(20_000).await;
    assert!(fixture.launches.try_recv().is_err());

    first.finish.send(Outcome::Cancelled).unwrap();
    step(0).await;
    step(9_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let retry = fixture.launch().await;
    assert_ne!(retry.run.key, first.run.key);
    assert_eq!(retry.run.cwd, first.run.cwd);
    assert_eq!(
        std::fs::read_to_string(retry.run.cwd.join("sample.txt")).unwrap(),
        "kept"
    );
    retry.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn stall_is_postponed_only_by_activity_from_the_current_attempt() {
    let mut fixture = Fixture::with_stall_timeout(vec![ticket("first", 1)], Some(200));
    let first = fixture.launch().await;
    step(150).await;
    first
        .events
        .send(SessionEvent::activity(first.run.key))
        .unwrap();
    step(0).await;
    step(150).await;
    assert!(!*first.stop.borrow());

    step(50).await;
    first
        .events
        .send(SessionEvent::activity(first.run.key + 1))
        .unwrap();
    step(0).await;
    step(50).await;
    assert!(*first.stop.borrow());
    first.finish.send(Outcome::Cancelled).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn stall_detection_accepts_nonpositive_timeouts_as_disabled() {
    for value in [0, -1] {
        let mut fixture = Fixture::with_stall_timeout(vec![ticket("first", 1)], Some(value));
        let first = fixture.launch().await;
        for _ in 0..3 {
            step(300_100).await;
            assert!(!*first.stop.borrow(), "{value}");
            assert!(fixture.launches.try_recv().is_err());
        }
        first.finish.send(Outcome::Cancelled).unwrap();
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn stall_does_not_retry_after_a_terminal_withdrawal_or_publication() {
    for (terminal, outcome) in [(true, Outcome::Cancelled), (false, Outcome::HandedOff)] {
        let mut fixture = Fixture::with_stall_timeout(vec![ticket("first", 1)], Some(200));
        let first = fixture.launch().await;
        step(300).await;
        assert!(*first.stop.borrow());
        if terminal {
            fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
            step(100).await;
            assert!(first.run.cwd.exists());
        }

        first.finish.send(outcome).unwrap();
        step(0).await;
        assert_eq!(first.run.cwd.exists(), !terminal);
        let refreshes = fixture.tracker.0.lock().unwrap().refreshes;
        step(20_000).await;
        assert!(fixture.launches.try_recv().is_err());
        assert_eq!(fixture.tracker.0.lock().unwrap().refreshes, refreshes);
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn selects_one_ticket_and_prepares_its_copy() {
    let mut excluded = ticket("excluded", 1);
    excluded.labels.clear();
    let mut fixture = Fixture::new(vec![
        ticket("second", 3),
        excluded,
        ticket("first", 2),
        ticket("first", 2),
    ]);
    let first = fixture.launch().await;
    assert_eq!(first.run.prompt, "change first");
    assert_eq!(
        std::fs::read_to_string(first.run.cwd.join("sample.txt")).unwrap(),
        "initial"
    );
    for _ in 0..3 {
        step(100).await;
        assert!(fixture.launches.try_recv().is_err());
    }
    first.finish.send(Outcome::Permanent("test")).unwrap();
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.prompt, "change second");
    second.finish.send(Outcome::Permanent("test")).unwrap();
    step(100).await;
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn retries_with_backoff_and_preserves_the_copy() {
    let mut fixture = Fixture::new(vec![ticket("first", 1)]);
    let first = fixture.launch().await;
    let copy = first.run.cwd.clone();
    std::fs::write(copy.join("sample.txt"), "modified").unwrap();
    first.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    step(9_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.cwd, copy);
    assert_eq!(
        std::fs::read_to_string(copy.join("sample.txt")).unwrap(),
        "modified"
    );
    retry.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    step(11_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Completed)
        .unwrap();
    step(0).await;
    step(999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Permanent("fixture"))
        .unwrap();
    for _ in 0..3 {
        step(100).await;
        assert!(fixture.launches.try_recv().is_err());
    }
    assert!(fixture.tracker.0.lock().unwrap().refreshes >= 3);
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn quota_handoff_preserves_the_copy_even_if_the_workflow_root_changes() {
    let (mut fixture, _) = Fixture::with_reload(vec![ticket("first", 1)]);
    let first = fixture.launch().await;
    assert_eq!(first.run.agent_kind, AgentKind::Codex);
    let copy = first.run.cwd.clone();
    git(
        &copy,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            "quota checkpoint",
        ],
    );
    std::fs::write(copy.join("sample.txt"), "working tree change").unwrap();
    let old = std::fs::read_to_string(fixture.workflow_path()).unwrap();
    let other_root = fixture._temp.path().join("new-root");
    fixture.replace_workflow(
        &old.replace("agent:\n", "agent:\n  fallback: [antigravity]\n")
            .replace(
                fixture._temp.path().join("workspaces").to_str().unwrap(),
                other_root.to_str().unwrap(),
            ),
    );
    assert!(fixture.launches.try_recv().is_err());
    let started = Instant::now();
    first.finish.send(Outcome::QuotaExhausted(None)).unwrap();
    let second = fixture.launch().await;
    assert_eq!(Instant::now(), started);
    assert_eq!(second.run.agent_kind, AgentKind::Antigravity);
    assert_eq!(second.run.cwd, copy);
    assert_eq!(
        std::fs::read_to_string(copy.join("sample.txt")).unwrap(),
        "working tree change"
    );
    let head = Command::new("git")
        .current_dir(&copy)
        .args(["log", "-1", "--format=%s"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&head.stdout).trim(),
        "quota checkpoint"
    );
    second.finish.send(Outcome::LocalHandoff).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn all_agents_on_quota_wait_for_the_first_reset_and_show_the_reason() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.fallback = vec![AgentKind::Antigravity];
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1), ticket("second", 2)];
    let (sender, launches) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches: sender,
            announce_session: false,
            review: None,
        },
    );
    let dashboard = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);
    let first = fixture.launch().await;
    first
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::minutes(1),
        )))
        .unwrap();
    let second = fixture.launch().await;
    assert_eq!(second.run.agent_kind, AgentKind::Antigravity);
    let snapshot = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(snapshot["running"][0]["resumed_from"], "codex");
    assert_eq!(
        snapshot["running"][0]["resume_reason"],
        "agent_quota_exhausted"
    );
    second.finish.send(Outcome::QuotaExhausted(None)).unwrap();
    step(0).await;
    step(100).await;
    let snapshot = dashboard_json(&dashboard, "/api/v1/state").await;
    let waiting = snapshot["retrying"].as_array().unwrap();
    assert_eq!(waiting.len(), 2);
    for row in waiting {
        assert_eq!(row["agent_kind"], "antigravity");
        assert_eq!(row["reason"], "agent_quota_wait");
        assert!(row["due_at"].as_str().is_some());
    }
    step(9_899).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.agent_kind, AgentKind::Antigravity);
    retry.finish.send(Outcome::Permanent("test")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn local_changes_wait_for_an_agent_that_can_publish() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.fallback = vec![AgentKind::Antigravity];
    workflow.settings.github_publish = Some(meloetta::workflow::GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: Some(meloetta::workflow::GitHubReviewSettings {
            automatic: None,
            label: Some("meloetta".into()),
            status: None,
            workflow: "nix.yml".into(),
        }),
        blocked: None,
    });
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::QuotaExhausted(None))
        .unwrap();
    let edit = fixture.launch().await;
    assert_eq!(edit.run.agent_kind, AgentKind::Antigravity);
    let copy = edit.run.cwd.clone();
    std::fs::write(copy.join("sample.txt"), "validated work").unwrap();
    edit.finish.send(Outcome::PublicationPending).unwrap();
    step(9_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let publication = fixture.launch().await;
    assert_eq!(publication.run.agent_kind, AgentKind::Codex);
    assert_eq!(publication.run.cwd, copy);
    assert_eq!(
        std::fs::read_to_string(copy.join("sample.txt")).unwrap(),
        "validated work"
    );
    assert!(publication.run.prompt.contains("github_handoff"));
    publication.finish.send(Outcome::ReviewReady).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn non_quota_failures_keep_the_usual_backoff_and_do_not_switch_agents() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.fallback = vec![AgentKind::Antigravity];
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);
    let active = fixture.launch().await;
    active
        .finish
        .send(Outcome::Transient("agent_temporarily_unavailable"))
        .unwrap();
    step(0).await;
    step(9_999).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.agent_kind, AgentKind::Codex);
    retry
        .finish
        .send(Outcome::Permanent("authentication_required"))
        .unwrap();
    step(30_000).await;
    assert!(fixture.launches.try_recv().is_err());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_single_agent_waits_for_the_announced_reset() {
    let mut fixture = Fixture::new(vec![ticket("first", 1)]);
    let active = fixture.launch().await;
    active
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::seconds(30),
        )))
        .unwrap();
    step(0).await;
    step(29_000).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1_000).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.agent_kind, AgentKind::Codex);
    assert_eq!(retry.run.cwd, active.run.cwd);
    retry.finish.send(Outcome::Permanent("test")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn quota_after_draft_publication_resumes_the_review_step() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.agent.fallback = vec![AgentKind::Codex];
    workflow.settings.github_publish = Some(meloetta::workflow::GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: Some(meloetta::workflow::GitHubReviewSettings {
            automatic: None,
            label: Some("meloetta".into()),
            status: None,
            workflow: "nix.yml".into(),
        }),
        blocked: None,
    });
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);
    let first = fixture.launch().await;
    first
        .events
        .send(SessionEvent::TrackReview {
            key: first.run.key,
            target: review_target(),
        })
        .unwrap();
    first.finish.send(Outcome::QuotaExhausted(None)).unwrap();
    step(0).await;
    step(30_000).await;
    assert!(fixture.launches.try_recv().is_err());
    step(10_000).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.agent_kind, AgentKind::Codex);
    assert_eq!(second.run.cwd, first.run.cwd);
    assert!(second.run.prompt.contains("github_handoff directement"));
    second.finish.send(Outcome::ReviewReady).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn publish_handoff_keeps_the_copy_and_releases_the_slot() {
    let mut fixture = Fixture::new(vec![ticket("first", 1), ticket("second", 2)]);
    let first = fixture.launch().await;
    assert_eq!(first.run.ticket.id, "first");
    first.finish.send(Outcome::HandedOff).unwrap();
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    second.finish.send(Outcome::Permanent("test")).unwrap();
    step(2_000).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(first.run.cwd.exists());
    assert_eq!(fixture.tracker.0.lock().unwrap().tickets[0].state, "open");
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn startup_cleans_only_owned_terminal_workspaces() {
    let capture = capture_logs();
    let (temp, workspaces, workflow) = workspace_fixture(100, 1);
    let mut closed = ticket("startup-terminal", 1);
    closed.state = "closed".into();
    closed.labels.clear();
    let mut foreign = ticket("startup-foreign", 1);
    foreign.state = "closed".into();
    let mut absent = ticket("startup-absent", 1);
    absent.state = "closed".into();
    let open = ticket("startup-open", 1);
    let (_stop, mut receiver) = watch::channel(false);
    let terminal_copy = workspaces.prepare(&closed, &mut receiver).await.unwrap();
    let foreign_copy = workspaces.prepare(&foreign, &mut receiver).await.unwrap();
    let open_copy = workspaces.prepare(&open, &mut receiver).await.unwrap();
    std::fs::write(foreign_copy.join(".git/meloetta-owner"), "other-ticket").unwrap();
    std::fs::write(open_copy.join("sample.txt"), "work in progress").unwrap();
    let absent_copy = workspaces.path(&absent);

    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![foreign, absent, closed, open];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, true);
    let launch = fixture.launch().await;
    assert_eq!(launch.run.cwd, open_copy);
    assert_eq!(
        std::fs::read_to_string(open_copy.join("sample.txt")).unwrap(),
        "work in progress"
    );
    assert!(!terminal_copy.exists());
    assert!(!absent_copy.exists());
    assert!(foreign_copy.exists());
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.lines().any(|line| {
        let record: Value = serde_json::from_str(line).unwrap();
        record["level"] == "WARN"
            && record["fields"]["event"] == "cleanup_failed"
            && record["fields"]["issue_id"] == "startup-foreign"
    }));
}

#[tokio::test(start_paused = true)]
async fn startup_polls_after_a_terminal_read_error() {
    let capture = capture_logs();
    let (temp, workspaces, workflow) = workspace_fixture(100, 1);
    let mut closed = ticket("startup-read-error-terminal", 1);
    closed.state = "closed".into();
    let (_stop, mut receiver) = watch::channel(false);
    let terminal_copy = workspaces.prepare(&closed, &mut receiver).await.unwrap();
    let tracker = FakeTracker::default();
    {
        let mut state = tracker.0.lock().unwrap();
        state.tickets = vec![closed, ticket("startup-read-error-open", 1)];
        state.terminal_read_error = Some("fixture terminal listing unavailable");
    }

    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, true);
    let launch = fixture.launch().await;
    assert_eq!(launch.run.ticket.id, "startup-read-error-open");
    assert!(terminal_copy.exists());
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.lines().any(|line| {
        let record: Value = serde_json::from_str(line).unwrap();
        record["level"] == "WARN"
            && record["fields"]["event"] == "startup_terminal_read_failed"
            && record["fields"]["reason"] == "fixture terminal listing unavailable"
    }));
}

#[tokio::test(start_paused = true)]
async fn stops_on_terminal_refresh_and_keeps_slot_until_confirmed() {
    let mut fixture = Fixture::new(vec![ticket("first", 1), ticket("second", 2)]);
    let first = fixture.launch().await;
    fixture.tracker.0.lock().unwrap().fail_reads = true;
    step(100).await;
    assert!(!*first.stop.borrow());
    {
        let mut tracker = fixture.tracker.0.lock().unwrap();
        tracker.fail_reads = false;
        tracker.tickets[0].state = "closed".into();
    }
    step(100).await;
    assert!(*first.stop.borrow());
    assert!(first.run.cwd.exists());
    assert!(fixture.launches.try_recv().is_err());
    first.finish.send(Outcome::Cancelled).unwrap();
    step(100).await;
    assert!(!first.run.cwd.exists());
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Cancelled)
        .unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn waits_for_blockers_then_dispatches_with_dependencies_in_the_prompt() {
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let body = "{% for blocker in issue.blocked_by %}{{ blocker.id }} {{ blocker.identifier }} {{ blocker.state }}{% endfor %}";
    let content = std::fs::read_to_string(&path)
        .unwrap()
        .replace("{{ issue.description }}", body);
    std::fs::write(&path, content).unwrap();
    let workflow = Workflow::load(&path).unwrap();
    let mut dependent = ticket("GH-502", 1);
    dependent.dispatchable = false;
    dependent.blocked_by.push(Blocker {
        id: Some("901".into()),
        identifier: Some("other/repo#5".into()),
        state: Some("open".into()),
    });

    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![dependent.clone()];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(!fixture.workspaces.path(&dependent).exists());

    {
        let mut state = fixture.tracker.0.lock().unwrap();
        state.tickets[0].blocked_by[0].state = Some("closed".into());
        state.tickets[0].dispatchable = true;
    }
    step(100).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.ticket.id, dependent.id);
    assert_eq!(launch.run.prompt, "901 other/repo#5 closed");

    {
        let mut state = fixture.tracker.0.lock().unwrap();
        state.tickets[0].blocked_by.push(Blocker {
            id: Some("902".into()),
            identifier: Some("GH-6".into()),
            state: Some("open".into()),
        });
        state.tickets[0].dispatchable = false;
    }
    step(100).await;
    assert!(*launch.stop.borrow());
    let copy = launch.run.cwd;
    launch.finish.send(Outcome::Cancelled).unwrap();
    step(100).await;
    assert!(copy.exists());
    assert!(fixture.launches.try_recv().is_err());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn failed_cleanup_blocks_reuse_but_not_other_tickets() {
    let first_ticket = ticket("first", 1);
    let mut fixture = Fixture::new(vec![first_ticket.clone(), ticket("second", 2)]);
    let first = fixture.launch().await;
    let path = fixture.workspaces.path(&first_ticket);
    let owner = path.join(".git/meloetta-owner");
    std::fs::write(&owner, "different owner").unwrap();
    fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    step(100).await;
    assert!(*first.stop.borrow());
    first.finish.send(Outcome::Cancelled).unwrap();
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.prompt, "change second");
    second.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.tracker.0.lock().unwrap().tickets[0].state = "open".into();
    step(200).await;
    assert!(fixture.launches.try_recv().is_err());
    std::fs::write(owner, "first").unwrap();
    step(100).await;
    let restarted = fixture.launch().await;
    assert_eq!(restarted.run.cwd, path);
    restarted
        .finish
        .send(Outcome::Permanent("fixture"))
        .unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn shutdown_cancels_the_agent_and_waits_for_confirmation() {
    let mut fixture = Fixture::new(vec![ticket("first", 1), ticket("second", 2)]);
    let first = fixture.launch().await;
    fixture.shutdown.send(true).unwrap();
    step(100).await;
    assert!(*first.stop.borrow());
    assert!(!fixture.task.is_finished());
    first.finish.send(Outcome::Cancelled).unwrap();
    fixture.task.await.unwrap();
    assert!(fixture.launches.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn nonterminal_withdrawal_preserves_copy() {
    let mut fixture = Fixture::new(vec![ticket("first", 1)]);
    let first = fixture.launch().await;
    fixture.tracker.0.lock().unwrap().tickets[0].labels.clear();
    step(100).await;
    assert!(*first.stop.borrow());
    first.finish.send(Outcome::Cancelled).unwrap();
    step(200).await;
    assert!(first.run.cwd.exists());
    assert!(fixture.launches.try_recv().is_err());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn finds_terminal_ticket_at_retry_deadline_and_cleans_without_launch() {
    let mut fixture = Fixture::new(vec![ticket("first", 1)]);
    let first = fixture.launch().await;
    first.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    step(9_000).await;
    assert!(first.run.cwd.exists());
    step(1_000).await;
    assert!(!first.run.cwd.exists());
    assert!(fixture.launches.try_recv().is_err());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn structured_logs_correlate_sessions_with_withdrawals_and_retries() {
    let capture = capture_logs();
    let mut first_ticket = ticket("logging-fixture", 1);
    first_ticket.description = Some("fixture private ticket body".into());
    let mut fixture = Fixture::new(vec![first_ticket]);
    let first = fixture.launch().await;
    first
        .finish
        .send(Outcome::Transient("transient_fixture"))
        .unwrap();
    step(0).await;
    step(10_000).await;
    let second = fixture.launch().await;
    fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    step(100).await;
    assert!(*second.stop.borrow());
    second.finish.send(Outcome::Cancelled).unwrap();
    step(100).await;
    fixture.stop().await;
    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(!logs.contains("fixture private ticket body"));
    let fields = logs
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap()["fields"].clone())
        .collect::<Vec<_>>();
    for (event, session) in [
        ("retry_scheduled", "fake-1"),
        ("withdrawn", "fake-2"),
        ("attempt_finished", "fake-2"),
    ] {
        assert!(
            fields.iter().any(|entry| entry["event"] == event
                && entry["session_id"] == session
                && entry["issue_id"] == "logging-fixture"),
            "{event}: {logs}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn local_handoff_survives_restart_until_the_operator_rearms_the_copy() {
    local_handoff_survives_restart(AgentKind::Antigravity, "antigravity").await;
}

#[tokio::test(start_paused = true)]
async fn claude_local_handoff_survives_restart_until_the_operator_rearms_the_copy() {
    local_handoff_survives_restart(AgentKind::Claude, "claude").await;
}

async fn local_handoff_survives_restart(kind: AgentKind, name: &str) {
    let capture = capture_logs();
    let issue = format!("{name}-without-usage");
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket(&issue, 1), ticket("second", 2)];
    let start = || {
        let mut workflow = Workflow::load(&path).unwrap();
        workflow.settings.agent.kind = kind;
        let (launches, pending) = mpsc::unbounded_channel();
        let mut runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches,
                announce_session: true,
                review: None,
            },
        );
        let router = runner.enable_dashboard().router();
        let (shutdown, receiver) = watch::channel(false);
        (
            tokio::spawn(runner.run(receiver)),
            shutdown,
            pending,
            router,
        )
    };

    let (task, shutdown, mut launches, router) = start();
    let first = wait_for_launch(&mut launches).await;
    let copy = first.run.cwd.clone();
    std::fs::write(copy.join("sample.txt"), "preserved").unwrap();
    first
        .events
        .send(SessionEvent::activity(first.run.key))
        .unwrap();
    step(60).await;
    let snapshot = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(snapshot["running"][0]["agent_kind"], name);
    assert_eq!(snapshot["running"][0]["tokens"], Value::Null);
    assert_eq!(
        snapshot["running"][0]["last_event"]["event"],
        "agent_activity"
    );
    assert_eq!(snapshot["codex_totals"]["total_tokens"], 0);
    assert_eq!(snapshot["codex_totals"]["seconds_running"], 0.0);
    assert_eq!(snapshot["agent_totals"]["seconds_running"], 0.06);
    assert_eq!(snapshot["metrics_by_agent"][name]["seconds_running"], 0.06);

    first.finish.send(Outcome::LocalHandoff).unwrap();
    step(0).await;
    let snapshot = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(
        snapshot["issues"][0]["last_result"]["event"],
        "local_handoff"
    );
    assert_eq!(snapshot["codex_totals"]["seconds_running"], 0.0);
    assert_eq!(snapshot["agent_totals"]["seconds_running"], 0.06);
    assert_eq!(snapshot["counts"]["retrying"], 0);
    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let metrics = logs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["fields"].clone())
        .find(|fields| fields["issue_id"] == issue && fields["event"] == "session_metrics")
        .unwrap();
    assert_eq!(metrics["agent_kind"], name);
    assert_eq!(metrics["seconds_running"], 0.06);
    assert_eq!(metrics["total_tokens"], 0);

    step(100).await;
    let second = wait_for_launch(&mut launches).await;
    assert_eq!(second.run.ticket.id, "second");
    second.finish.send(Outcome::Permanent("fixture")).unwrap();
    shutdown.send(true).unwrap();
    task.await.unwrap();
    tracker.0.lock().unwrap().tickets.truncate(1);

    let (task, shutdown, mut launches, router) = start();
    step(5000).await;
    assert!(matches!(
        launches.try_recv(),
        Err(mpsc::error::TryRecvError::Empty)
    ));
    let detail = dashboard_json(&router, &format!("/api/v1/{issue}")).await;
    assert_eq!(detail["last_result"]["event"], "local_handoff");
    assert!(detail["git"].is_object());
    std::fs::remove_file(copy.join(".git/meloetta-local-handoff")).unwrap();
    step(100).await;
    let resumed = wait_for_launch(&mut launches).await;
    assert_eq!(resumed.run.cwd, copy);
    assert_eq!(
        std::fs::read_to_string(copy.join("sample.txt")).unwrap(),
        "preserved"
    );
    resumed.finish.send(Outcome::LocalHandoff).unwrap();
    step(0).await;
    shutdown.send(true).unwrap();
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn antigravity_obeys_its_own_stall_timeout_and_tracker_withdrawal() {
    use meloetta::workflow::AgentKind;

    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.antigravity.stall_timeout_ms = 200;
    workflow.settings.codex.stall_timeout_ms = 0;
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

    let stalled = fixture.launch().await;
    step(300).await;
    assert!(*stalled.stop.borrow());
    stalled.finish.send(Outcome::Cancelled).unwrap();
    step(0).await;
    step(10_000).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.cwd, stalled.run.cwd);
    fixture.tracker.0.lock().unwrap().on_refresh = Some(Withdrawal::Unlabelled);
    step(100).await;
    assert!(*retry.stop.borrow());
    retry.finish.send(Outcome::LocalHandoff).unwrap();
    step(0).await;
    assert!(!retry.run.cwd.join(".git/meloetta-local-handoff").exists());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn grok_quota_failover_records_metrics_logs_and_local_handoff() {
    let capture = capture_logs();
    let issue = "grok-failover-metrics";
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.agent.fallback = vec![AgentKind::Grok];
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket(issue, 1)];
    let (launch, mut launches) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker,
        FakeAgent {
            launches: launch,
            announce_session: true,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(runner.run(receiver));

    let first = wait_for_launch(&mut launches).await;
    assert_eq!(first.run.agent_kind, AgentKind::Antigravity);
    step(20).await;
    first
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::seconds(60),
        )))
        .unwrap();
    step(0).await;

    let second = wait_for_launch(&mut launches).await;
    assert_eq!(second.run.agent_kind, AgentKind::Grok);
    assert_eq!(second.run.cwd, first.run.cwd);
    second
        .events
        .send(SessionEvent::activity(second.run.key))
        .unwrap();
    second
        .events
        .send(SessionEvent::Metrics {
            key: second.run.key,
            usage: TokenUsage {
                input_tokens: Some(100),
                output_tokens: Some(7),
                total_tokens: Some(107),
            },
            rate_limits: None,
        })
        .unwrap();
    step(80).await;

    let snapshot = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(snapshot["running"][0]["agent_kind"], "grok");
    assert_eq!(snapshot["running"][0]["resumed_from"], "antigravity");
    assert_eq!(
        snapshot["running"][0]["resume_reason"],
        "agent_quota_exhausted"
    );
    assert_eq!(
        snapshot["running"][0]["tokens"],
        json!({"input_tokens": 100, "output_tokens": 7, "total_tokens": 107})
    );
    assert_eq!(snapshot["metrics_by_agent"]["grok"]["total_tokens"], 107);
    assert_eq!(
        snapshot["metrics_by_agent"]["grok"]["seconds_running"],
        0.08
    );
    assert_eq!(snapshot["agent_totals"]["total_tokens"], 107);

    second.finish.send(Outcome::LocalHandoff).unwrap();
    step(0).await;
    assert!(second.run.cwd.join(".git/meloetta-local-handoff").exists());
    let final_snapshot = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(
        final_snapshot["issues"][0]["last_result"]["event"],
        "local_handoff"
    );
    assert_eq!(
        final_snapshot["metrics_by_agent"]["grok"]["seconds_running"],
        0.08
    );

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let metrics = logs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["fields"].clone())
        .find(|fields| {
            fields["issue_id"] == issue
                && fields["event"] == "session_metrics"
                && fields["agent_kind"] == "grok"
        })
        .unwrap();
    assert_eq!(metrics["input_tokens"], 100);
    assert_eq!(metrics["output_tokens"], 7);
    assert_eq!(metrics["total_tokens"], 107);

    shutdown.send(true).unwrap();
    task.await.unwrap();
}

async fn run_antigravity_fixture(
    run: Run,
    stop: watch::Receiver<bool>,
    events: mpsc::UnboundedSender<SessionEvent>,
    scenario: &str,
) -> Outcome {
    std::fs::write(run.cwd.join("scenario.txt"), scenario).unwrap();
    let settings = AntigravitySettings {
        executable: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/fake_antigravity.sh"),
        turn_timeout_ms: 5_000,
        ..Default::default()
    };
    let agent = Antigravity::new(&settings, "LANG").unwrap();
    // Run the CLI with real I/O deadlines while the orchestrator clock stays paused.
    tokio::task::spawn_blocking(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(agent.run(run, stop, events))
    })
    .await
    .unwrap()
}

#[tokio::test(start_paused = true)]
async fn headless_refusal_during_quota_switches_and_a_plain_refusal_does_not() {
    let capture = capture_logs();
    let quota_issue = "quota-with-refusal";
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.agent.fallback = vec![AgentKind::Grok];
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket(quota_issue, 1)];
    let (launch, mut launches) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker,
        FakeAgent {
            launches: launch,
            announce_session: false,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(runner.run(receiver));

    let first = wait_for_launch(&mut launches).await;
    assert_eq!(first.run.agent_kind, AgentKind::Antigravity);
    let copy = first.run.cwd.clone();
    let outcome =
        run_antigravity_fixture(first.run, first.stop, first.events, "quota_soft_deny").await;
    let Outcome::QuotaExhausted(Some(reset)) = outcome.classification() else {
        panic!("expected a dated quota after the headless refusal, got {outcome:?}");
    };
    let quota_retry_at = reset
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    first.finish.send(outcome).unwrap();
    step(0).await;
    let second = wait_for_launch(&mut launches).await;
    assert_eq!(second.run.agent_kind, AgentKind::Grok);
    assert_eq!(second.run.cwd, copy);
    assert!(
        second
            .run
            .prompt
            .contains("Reprends la tentative à partir de la copie existante.")
    );
    let switched = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(switched["running"][0]["agent_kind"], "grok");
    assert_eq!(switched["running"][0]["resumed_from"], "antigravity");
    assert_eq!(
        switched["running"][0]["resume_reason"],
        "agent_quota_exhausted"
    );
    assert_eq!(switched["running"][0]["quota_retry_at"], quota_retry_at);
    assert_eq!(
        switched["issues"][0]["last_result"]["event"],
        "agent_quota_exhausted"
    );
    assert_eq!(
        switched["issues"][0]["last_result"]["reason"],
        "agent_quota_exhausted"
    );
    second.finish.send(Outcome::LocalHandoff).unwrap();
    step(0).await;
    shutdown.send(true).unwrap();
    task.await.unwrap();

    let events = capture.events(quota_issue);
    assert!(events.iter().any(|entry| {
        let fields = &entry["fields"];
        fields["event"] == "retry_scheduled" && fields["delay_ms"] == 0
    }));
    let suspension = events
        .iter()
        .map(|entry| &entry["fields"])
        .find(|fields| fields["event"] == "agent_suspended")
        .expect("missing agent suspension after the quota");
    assert_eq!(suspension["agent_kind"], "Antigravity");
    assert_eq!(suspension["reason"], "agent_quota_exhausted");
    assert_eq!(suspension["reset_announced"], true);
    assert_eq!(suspension["due_at"], quota_retry_at);
    assert!(
        events
            .iter()
            .all(|entry| !entry.to_string().contains("antigravity_permission_denied"))
    );

    let refused_issue = "refusal-without-quota";
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.agent.fallback = vec![AgentKind::Grok];
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket(refused_issue, 1)];
    let (launch, mut launches) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces,
        tracker,
        FakeAgent {
            launches: launch,
            announce_session: false,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(runner.run(receiver));
    let refused = wait_for_launch(&mut launches).await;
    assert_eq!(refused.run.agent_kind, AgentKind::Antigravity);
    let outcome =
        run_antigravity_fixture(refused.run, refused.stop, refused.events, "soft_deny").await;
    refused.finish.send(outcome).unwrap();
    step(0).await;
    step(30_000).await;
    assert!(launches.try_recv().is_err());
    let blocked = dashboard_json(&router, "/api/v1/state").await;
    assert!(blocked["running"].as_array().unwrap().is_empty());
    assert!(blocked["retrying"].as_array().unwrap().is_empty());
    assert_eq!(blocked["issues"][0]["last_result"]["event"], "failed");
    assert_eq!(
        blocked["issues"][0]["last_result"]["reason"],
        "antigravity_permission_denied"
    );
    shutdown.send(true).unwrap();
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn grok_obeys_its_own_stall_timeout_and_disables_when_non_positive() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Grok;
    workflow.settings.grok.stall_timeout_ms = 200;
    workflow.settings.codex.stall_timeout_ms = 0;
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

    let stalled = fixture.launch().await;
    assert_eq!(stalled.run.agent_kind, AgentKind::Grok);
    step(300).await;
    assert!(*stalled.stop.borrow());
    stalled.finish.send(Outcome::Cancelled).unwrap();
    step(0).await;
    step(10_000).await;
    let retry = fixture.launch().await;
    assert_eq!(retry.run.agent_kind, AgentKind::Grok);
    assert_eq!(retry.run.cwd, stalled.run.cwd);
    retry.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;

    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Grok;
    workflow.settings.grok.stall_timeout_ms = 0;
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("second", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

    let active = fixture.launch().await;
    step(1_000).await;
    assert!(!*active.stop.borrow());
    active.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}

#[derive(Clone)]
struct ClaudeWithFallback {
    claude: Claude,
    codex_has_quota: bool,
    launches: mpsc::UnboundedSender<(AgentKind, PathBuf)>,
}

impl Agent for ClaudeWithFallback {
    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let agent = self.clone();
        async move {
            let _ = agent.launches.send((run.agent_kind, run.cwd.clone()));
            if run.agent_kind == AgentKind::Claude {
                agent.claude.run(run, stop, events).await
            } else {
                std::fs::write(run.cwd.join("checkpoint.txt"), "Codex").unwrap();
                if agent.codex_has_quota {
                    Outcome::QuotaExhausted(None)
                } else {
                    Outcome::LocalHandoff
                }
            }
        }
    }
}

fn claude_workflow_fixture(
    scenario: &str,
) -> (tempfile::TempDir, Workspaces, Workflow, FakeTracker, Claude) {
    let (temp, workspaces, mut workflow) = workspace_fixture(25, 1);
    let source = temp.path().join("source");
    std::fs::write(source.join("scenario.txt"), scenario).unwrap();
    git(&source, &["add", "scenario.txt"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "Claude scenario",
        ],
    );
    workflow.settings.claude = ClaudeSettings {
        executable: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_claude.sh"),
        ..Default::default()
    };
    let claude = Claude::new(&workflow.settings.claude, "TEST_TRACKER_TOKEN").unwrap();
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("GH-73", 1)];
    (temp, workspaces, workflow, tracker, claude)
}

#[tokio::test]
async fn claude_switches_in_both_directions_on_quota_and_preserves_the_copy() {
    for (primary, fallback, scenario, usage) in [
        (AgentKind::Claude, AgentKind::Codex, "quota", 10),
        (AgentKind::Codex, AgentKind::Claude, "success", 25),
    ] {
        let (_temp, workspaces, mut workflow, tracker, claude) = claude_workflow_fixture(scenario);
        workflow.settings.agent.kind = primary;
        workflow.settings.agent.fallback = vec![fallback];
        let (launches, mut started) = mpsc::unbounded_channel();
        let mut runner = Orchestrator::new(
            workflow,
            workspaces,
            tracker,
            ClaudeWithFallback {
                claude,
                codex_has_quota: primary == AgentKind::Codex,
                launches,
            },
        );
        let router = runner.enable_dashboard().router();
        let (shutdown, receiver) = watch::channel(false);
        let worker = tokio::spawn(runner.run(receiver));
        timeout(Duration::from_secs(8), async {
            let (kind, copy) = started.recv().await.unwrap();
            assert_eq!(kind, primary);
            assert_eq!(started.recv().await.unwrap(), (fallback, copy.clone()));
            let snapshot = loop {
                let state = dashboard_json(&router, "/api/v1/state").await;
                if state["issues"][0]["last_result"]["event"] == "local_handoff" {
                    break state;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            };
            assert!(copy.join(".git/meloetta-local-handoff").is_file());
            assert_eq!(
                std::fs::read_to_string(copy.join("checkpoint.txt")).unwrap(),
                "Codex"
            );
            assert_eq!(
                std::fs::read_to_string(copy.join("cwd.txt"))
                    .unwrap()
                    .trim(),
                copy.to_str().unwrap()
            );
            assert_eq!(
                snapshot["metrics_by_agent"]["claude"]["total_tokens"],
                usage
            );
            assert!(
                snapshot["metrics_by_agent"]["claude"]["seconds_running"]
                    .as_f64()
                    .unwrap()
                    > 0.0
            );
            let detail = dashboard_json(&router, "/api/v1/GH-73").await;
            let transition = if primary == AgentKind::Claude {
                "Bascule d’agent : Claude → Codex"
            } else {
                "Bascule d’agent : Codex → Claude"
            };
            assert!(
                detail["activity"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|step| step["summary"] == transition)
            );
            shutdown.send(true).unwrap();
            worker.await.unwrap();
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn claude_stall_limit_stops_the_process_and_schedules_a_retry() {
    let (_temp, workspaces, mut workflow, tracker, claude) = claude_workflow_fixture("stalled");
    workflow.settings.agent.kind = AgentKind::Claude;
    workflow.settings.claude.stall_timeout_ms = 250;
    workflow.settings.codex.stall_timeout_ms = 0;
    let mut runner = Orchestrator::new(workflow, workspaces, tracker, claude);
    let router = runner.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let worker = tokio::spawn(runner.run(receiver));
    timeout(Duration::from_secs(8), async {
        loop {
            let state = dashboard_json(&router, "/api/v1/state").await;
            if state["retrying"][0]["reason"] == "agent_stalled" {
                assert!(
                    state["metrics_by_agent"]["claude"]["seconds_running"]
                        .as_f64()
                        .unwrap()
                        > 0.0
                );
                assert_eq!(state["counts"]["running"], 0);
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        shutdown.send(true).unwrap();
        worker.await.unwrap();
    })
    .await
    .unwrap();
}

#[tokio::test(start_paused = true)]
async fn hot_reload_validates_grok_executable_and_switches_to_grok() {
    hot_reload_validates_executable(AgentKind::Grok, "Grok").await;
}

#[tokio::test(start_paused = true)]
async fn hot_reload_validates_claude_executable_and_switches_to_claude() {
    hot_reload_validates_executable(AgentKind::Claude, "Claude").await;
}

async fn hot_reload_validates_executable(kind: AgentKind, label: &str) {
    use meloetta::adapters::grok::Grok;
    use std::os::unix::fs::PermissionsExt;

    let capture = capture_logs();
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let workflow_path = temp.path().join("WORKFLOW.md");
    let source = temp.path().join("source");
    let root = temp.path().join("workspaces");
    let name = label.to_ascii_lowercase();
    let valid = temp.path().join(format!("{name}-bin"));
    std::fs::write(&valid, "#!/usr/bin/env bash\nexit 0\n").unwrap();
    std::fs::set_permissions(&valid, std::fs::Permissions::from_mode(0o700)).unwrap();

    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket(&format!("{name}-reload"), 1)];
    let tracker_clone = tracker.clone();
    let (launch, launches) = mpsc::unbounded_channel();
    let runner = Orchestrator::from_workflow(workflow_path.clone(), move |workflow| {
        let settings = &workflow.settings;
        if settings
            .agent
            .preference()
            .any(|candidate| candidate == kind)
        {
            let token_name = settings.tracker.provider.token_name();
            match kind {
                AgentKind::Grok => {
                    Grok::new(&settings.grok, token_name)?;
                }
                AgentKind::Claude => {
                    Claude::new(&settings.claude, token_name)?;
                }
                _ => unreachable!(),
            }
        }
        let workspaces = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
            .map_err(|error| format!("invalid workspace configuration: {error}"))?;
        Ok((
            workspaces,
            tracker_clone.clone(),
            FakeAgent {
                launches: launch.clone(),
                announce_session: false,
                review: None,
            },
        ))
    })
    .unwrap();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);

    let first = fixture.launch().await;
    assert_eq!(first.run.agent_kind, AgentKind::Codex);

    let workflow_for = |selection: &str, executable: &Path| {
        format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $GITHUB_TEST_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: {}\n  source: {}\npolling:\n  interval_ms: 100\nagent:\n  {selection}\n  max_retry_backoff_ms: 12000\n  max_turns: 1\n{name}:\n  executable: {}\n---\n{{{{ issue.description }}}}",
            root.display(),
            source.display(),
            executable.display(),
        )
    };
    let missing = fixture._temp.path().join("missing-bin");
    fixture.replace_workflow(&workflow_for(&format!("fallback: [{name}]"), &missing));
    first.finish.send(Outcome::Transient("retry")).unwrap();
    step(100).await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.lines().any(|line| {
        let record: Value = serde_json::from_str(line).unwrap();
        record["fields"]["event"] == "workflow_reload_failed"
            && record["fields"]["reason"].as_str().is_some_and(|reason| {
                reason.contains(&format!("{label} executable is unavailable"))
            })
    }));

    assert!(fixture.launches.try_recv().is_err());
    fixture.replace_workflow(&workflow_for(&format!("kind: {name}"), &valid));
    step(10_000).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.agent_kind, kind);
    second.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn dashboard_exposes_title_live_activity_lifecycle_turn_summary_and_git_overview() {
    use meloetta::agent::{ActivityKind, ActivityStatus, ActivityStep};

    let (temp, workspaces, workflow) = workspace_fixture(100, 1);
    let tracker = FakeTracker::default();
    let mut issue = ticket("GH-40", 1);
    issue.title = "Afficher le fil d'activité en direct".into();
    tracker.0.lock().unwrap().tickets = vec![issue.clone()];
    let (launches, pending) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches,
            announce_session: true,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, pending, runner);

    let launch = fixture.launch().await;
    let copy = launch.run.cwd.clone();
    // Create a local commit and dirty file in the workspace
    std::fs::write(copy.join("work.txt"), "hello\n").unwrap();
    let status = std::process::Command::new("git")
        .current_dir(&copy)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "add",
            "work.txt",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let status = std::process::Command::new("git")
        .current_dir(&copy)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "feat: live activity",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::write(copy.join("notes.txt"), "dirty\n").unwrap();

    launch
        .events
        .send(SessionEvent::activity_step(
            launch.run.key,
            ActivityStep::new(
                ActivityKind::Command,
                "cargo test --locked",
                Some(ActivityStatus::Running),
            )
            .unwrap(),
        ))
        .unwrap();
    launch
        .events
        .send(SessionEvent::activity_summary(
            launch.run.key,
            ActivityStep::new(
                ActivityKind::Message,
                "Tests passés",
                Some(ActivityStatus::Completed),
            ),
            "Compte rendu complet du tour.".into(),
        ))
        .unwrap();
    step(0).await;

    let state = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(
        state["running"][0]["issue_title"],
        "Afficher le fil d'activité en direct"
    );
    assert_eq!(state["running"][0]["current_activity"]["kind"], "message");
    assert_eq!(
        state["running"][0]["current_activity"]["summary"],
        "Tests passés"
    );

    let detail = dashboard_json(&router, "/api/v1/GH-40").await;
    assert_eq!(
        detail["issue_title"],
        "Afficher le fil d'activité en direct"
    );
    assert_eq!(detail["last_turn_summary"], "Compte rendu complet du tour.");
    let timeline = detail["activity"].as_array().unwrap();
    assert!(timeline.iter().any(|step| {
        step["kind"] == "lifecycle"
            && step["summary"]
                .as_str()
                .is_some_and(|s| s.contains("Tentative lancée (Codex)"))
    }));
    assert!(
        timeline
            .iter()
            .any(|step| { step["kind"] == "command" && step["summary"] == "cargo test --locked" })
    );
    assert_eq!(detail["git"]["commits_ahead_total"], 1);
    assert_eq!(
        detail["git"]["commits_ahead"][0]["subject"],
        "feat: live activity"
    );
    assert_eq!(detail["git"]["files_total"], 1);
    assert_eq!(detail["git"]["files"][0]["path"], "notes.txt");
    assert_eq!(detail["git"]["files"][0]["status"], "untracked");

    // Clean up workspace (terminal withdrawal) and verify GET /api/v1/GH-40 returns git: null with 200 OK
    fixture.tracker.0.lock().unwrap().tickets = vec![Ticket {
        state: "closed".into(),
        dispatchable: false,
        ..issue
    }];
    step(100).await;
    launch.finish.send(Outcome::Cancelled).unwrap();
    step(0).await;

    let after_cleanup = dashboard_json(&router, "/api/v1/GH-40").await;
    assert_eq!(after_cleanup["git"], Value::Null);
    assert_eq!(after_cleanup["last_event"]["event"], "withdrawn");
    fixture.stop().await;
}

async fn wait_for_event(capture: &LogCapture, issue_id: &str, event: &str) -> Value {
    timeout(Duration::from_secs(5), async {
        loop {
            if let Some(found) = capture
                .events(issue_id)
                .into_iter()
                .find(|entry| entry["fields"]["event"] == event)
            {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for event {event} on {issue_id}"))
}

async fn wait_for_predicate(mut check: impl FnMut() -> bool, label: &str) {
    timeout(Duration::from_secs(5), async {
        while !check() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {label}"));
}

#[tokio::test]
async fn workspace_hooks_run_in_lifecycle_order_and_skip_after_create_on_reuse() {
    let (temp, workspaces, mut workflow) = workspace_fixture(50, 1);
    let trace = temp.path().join("lifecycle.log");
    workflow.settings.hooks = HooksSettings {
        after_create: Some(format!(
            "printf 'after_create:%s\\n' \"$PWD\" >> '{}'\n",
            trace.display()
        )),
        before_run: Some(format!(
            "printf 'before_run:%s\\n' \"$PWD\" >> '{}'\n",
            trace.display()
        )),
        after_run: Some(format!(
            "printf 'after_run:%s\\n' \"$PWD\" >> '{}'\n",
            trace.display()
        )),
        before_remove: Some(format!(
            "printf 'before_remove:%s\\n' \"$PWD\" >> '{}'\n",
            trace.display()
        )),
        timeout_ms: 5_000,
    };
    let issue = ticket("GH-610", 1);
    let copy = workspaces.path(&issue);
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![issue.clone()];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

    // Attempt 1: after_create -> before_run -> agent -> after_run
    let first = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    let expected = copy.display().to_string();
    assert_eq!(
        std::fs::read_to_string(&trace)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        vec![
            format!("after_create:{expected}"),
            format!("before_run:{expected}"),
        ]
    );
    first.finish.send(Outcome::Completed).unwrap();

    // Attempt 2 (continuation after 1s): no after_create, before_run -> agent
    let second = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&trace)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        vec![
            format!("after_create:{expected}"),
            format!("before_run:{expected}"),
            format!("after_run:{expected}"),
            format!("before_run:{expected}"),
        ]
    );

    // Terminal withdrawal: agent cancelled -> after_run -> before_remove -> directory removed
    fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    let mut stop = second.stop;
    timeout(
        Duration::from_secs(5),
        stop.wait_for(|requested| *requested),
    )
    .await
    .unwrap()
    .unwrap();
    second.finish.send(Outcome::Cancelled).unwrap();
    wait_for_predicate(|| !copy.exists(), "terminal workspace removal").await;
    assert_eq!(
        std::fs::read_to_string(&trace)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        vec![
            format!("after_create:{expected}"),
            format!("before_run:{expected}"),
            format!("after_run:{expected}"),
            format!("before_run:{expected}"),
            format!("after_run:{expected}"),
            format!("before_remove:{expected}"),
        ]
    );
    fixture.stop().await;
}

#[derive(Default)]
struct RetryingBase(AtomicUsize);

impl WorkspaceBaseSync for RetryingBase {
    fn sync<'a>(
        &'a self,
        path: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err("fake-sensitive-fetch-error".into());
            }
            git(path, &["reset", "--hard", "HEAD"]);
            Ok(())
        })
    }
}

#[tokio::test]
async fn workspace_base_failure_retries_after_backoff_without_starting_hooks_or_agent() {
    let capture = capture_logs();
    let (temp, workspaces, mut workflow) = workspace_fixture(50, 1);
    let marker = temp.path().join("hook-ran");
    workflow.settings.hooks = HooksSettings {
        after_create: Some(format!("printf create >> '{}'", marker.display())),
        before_run: Some(format!("printf run >> '{}'", marker.display())),
        ..HooksSettings::default()
    };
    let base = Arc::new(RetryingBase::default());
    let workspaces = workspaces.with_base_sync(base.clone());
    let mut issue = ticket("base-fetch-retry", 1);
    issue.identifier = "GH-620".into();
    let copy = workspaces.path(&issue);
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![issue.clone()];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

    let retry = wait_for_event(capture, &issue.id, "retry_scheduled").await;
    assert_eq!(retry["fields"]["reason"], "workspace_base_sync_failed");
    assert_eq!(retry["fields"]["issue_identifier"], issue.identifier);
    assert!(retry["fields"]["delay_ms"].as_u64().unwrap() >= 9_900);
    let failure = wait_for_event(capture, &issue.id, "workspace_base_sync_failed").await;
    assert_eq!(failure["fields"]["issue_identifier"], issue.identifier);
    assert!(
        !serde_json::to_string(&capture.events(&issue.id))
            .unwrap()
            .contains("fake-sensitive-fetch-error")
    );
    let mut remaining = std::fs::read_dir(copy.parent().unwrap())
        .unwrap()
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    remaining.sort();
    assert_eq!(
        remaining,
        [observability_file(&fixture), fixture.recovery_file()]
    );
    assert!(!marker.exists());
    assert!(fixture.launches.try_recv().is_err());
    assert_eq!(base.0.load(Ordering::SeqCst), 1);

    tokio::time::pause();
    step(5_000).await;
    assert_eq!(base.0.load(Ordering::SeqCst), 1);
    assert!(fixture.launches.try_recv().is_err());
    step(5_100).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.cwd, copy);
    assert_eq!(std::fs::read_to_string(marker).unwrap(), "createrun");
    assert_eq!(
        std::fs::read_to_string(copy.join("sample.txt")).unwrap(),
        "initial"
    );
    assert_eq!(base.0.load(Ordering::SeqCst), 2);
    launch.finish.send(Outcome::Completed).unwrap();
    fixture.stop().await;
}

struct PendingBase(tokio::sync::Notify);

impl WorkspaceBaseSync for PendingBase {
    fn sync<'a>(
        &'a self,
        _path: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            self.0.notify_one();
            std::future::pending().await
        })
    }
}

#[tokio::test]
async fn workspace_base_cancellation_removes_the_provisional_copy() {
    let (_temp, workspaces, _) = workspace_fixture(50, 1);
    let base = Arc::new(PendingBase(tokio::sync::Notify::new()));
    let workspaces = workspaces.with_base_sync(base.clone());
    let issue = ticket("GH-621", 1);
    let copy = workspaces.path(&issue);
    let (cancel, mut stop) = watch::channel(false);
    let (result, ()) = tokio::join!(workspaces.prepare(&issue, &mut stop), async {
        base.0.notified().await;
        cancel.send(true).unwrap();
    });
    assert!(result.is_err());
    assert_eq!(
        std::fs::read_dir(copy.parent().unwrap()).unwrap().count(),
        0
    );
}

#[tokio::test]
async fn workspace_base_retry_uses_the_reloaded_publication_settings() {
    let capture = capture_logs();
    let (temp, workspaces, _) = workspace_fixture(50, 1);
    let workflow_path = temp.path().join("WORKFLOW.md");
    let local_workflow = std::fs::read_to_string(&workflow_path).unwrap();
    let remote_workflow = local_workflow.replacen(
        "workspace:\n",
        "github_publish:\n  base: main\nworkspace:\n",
        1,
    );
    std::fs::write(&workflow_path, remote_workflow).unwrap();
    let issue = ticket("GH-622", 1);
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![issue.clone()];
    let base = Arc::new(RetryingBase::default());
    let config_base = base.clone();
    let config_tracker = tracker.clone();
    let (launch, launches) = mpsc::unbounded_channel();
    let runner = Orchestrator::from_workflow(workflow_path, move |workflow| {
        let settings = &workflow.settings;
        let workspaces = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
            .map_err(|error| error.to_string())?;
        let workspaces = if settings.github_publish.is_some() {
            workspaces.with_base_sync(config_base.clone())
        } else {
            workspaces
        };
        Ok((
            workspaces,
            config_tracker.clone(),
            FakeAgent {
                launches: launch.clone(),
                announce_session: false,
                review: None,
            },
        ))
    })
    .unwrap();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);
    wait_for_event(capture, &issue.id, "retry_scheduled").await;
    fixture.replace_workflow(&local_workflow);

    tokio::time::pause();
    step(10_100).await;
    let launch = fixture.launch().await;
    assert_eq!(base.0.load(Ordering::SeqCst), 1);
    assert_eq!(
        std::fs::read_to_string(launch.run.cwd.join("sample.txt")).unwrap(),
        "initial"
    );
    launch.finish.send(Outcome::Completed).unwrap();
    fixture.stop().await;
}

#[tokio::test]
async fn blocking_hooks_abort_preparation_or_attempt_on_failure_and_timeout() {
    let capture = capture_logs();
    let cases = [
        (
            "GH-611",
            HooksSettings {
                after_create: Some("echo bad-create >&2; exit 2".into()),
                before_run: Some("echo should-not-run > \"$PWD/before-ran\"".into()),
                after_run: Some("echo should-not-run > \"$PWD/after-ran\"".into()),
                before_remove: None,
                timeout_ms: 5_000,
            },
            false,
            "after_create_hook_failed",
        ),
        (
            "GH-612",
            HooksSettings {
                after_create: Some("sleep 30".into()),
                before_run: Some("echo should-not-run".into()),
                after_run: Some("echo should-not-run".into()),
                before_remove: None,
                timeout_ms: 150,
            },
            false,
            "after_create_hook_timeout",
        ),
        (
            "GH-613",
            HooksSettings {
                after_create: Some("touch .created".into()),
                before_run: Some("echo bad-before >&2; exit 4".into()),
                after_run: Some("touch .after-should-not-run".into()),
                before_remove: None,
                timeout_ms: 5_000,
            },
            true,
            "before_run_hook_failed",
        ),
        (
            "GH-614",
            HooksSettings {
                after_create: Some("touch .created".into()),
                before_run: Some("sleep 30".into()),
                after_run: Some("touch .after-should-not-run".into()),
                before_remove: None,
                timeout_ms: 150,
            },
            true,
            "before_run_hook_timeout",
        ),
    ];

    for (issue_id, hooks, copy_should_exist, expected_reason) in cases {
        let (temp, workspaces, mut workflow) = workspace_fixture(50, 1);
        workflow.settings.hooks = hooks;
        let issue = ticket(issue_id, 1);
        let copy = workspaces.path(&issue);
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = vec![issue];
        let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

        let retry_log = wait_for_event(capture, issue_id, "retry_scheduled").await;
        assert_eq!(retry_log["fields"]["reason"], expected_reason);
        assert!(
            fixture.launches.try_recv().is_err(),
            "agent must not launch when {expected_reason}"
        );
        assert_eq!(copy.exists(), copy_should_exist);
        if copy_should_exist {
            assert!(copy.join(".created").exists());
            assert!(!copy.join(".after-should-not-run").exists());
        }
        fixture.stop().await;
    }
}

#[tokio::test]
async fn nonblocking_hooks_allow_attempt_continuation_and_cleanup_on_failure_and_timeout() {
    let capture = capture_logs();
    let (temp, workspaces, mut workflow) = workspace_fixture(50, 1);
    let startup_ticket = Ticket {
        state: "closed".into(),
        dispatchable: false,
        labels: Vec::new(),
        ..ticket("GH-615-closed", 1)
    };
    let active_ticket = ticket("GH-615-open", 1);
    let (_tx, mut stop) = watch::channel(false);
    let startup_copy = workspaces
        .prepare(&startup_ticket, &mut stop)
        .await
        .unwrap();
    let active_copy = workspaces.path(&active_ticket);
    let markers = temp.path().join("nonblocking.log");

    workflow.settings.hooks = HooksSettings {
        after_create: None,
        before_run: None,
        after_run: Some(format!(
            "echo after_run >> '{}'\nexit 11\n",
            markers.display()
        )),
        before_remove: Some(format!(
            "echo before_remove >> '{}'\nsleep 30\n",
            markers.display()
        )),
        timeout_ms: 150,
    };

    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![startup_ticket.clone(), active_ticket.clone()];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);

    // Startup cleanup: before_remove times out, logs warning, and still removes closed copy
    let first = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(!startup_copy.exists());
    assert!(capture.events(&startup_ticket.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_timed_out" && entry["fields"]["hook"] == "before_remove"
    }));

    // Attempt 1 completes; after_run exits 11, logs warning, and continuation retry STILL launches attempt 2
    first.finish.send(Outcome::Completed).unwrap();
    let second = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(capture.events(&active_ticket.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_failed" && entry["fields"]["hook"] == "after_run"
    }));

    // Active ticket closes during continuation retry refresh: before_remove times out and workspace is STILL deleted
    second.finish.send(Outcome::Completed).unwrap();
    wait_for_predicate(
        || {
            capture
                .events(&active_ticket.id)
                .iter()
                .filter(|entry| entry["fields"]["event"] == "retry_scheduled")
                .count()
                >= 2
        },
        "second continuation retry scheduled",
    )
    .await;
    fixture.tracker.0.lock().unwrap().tickets[1].state = "closed".into();
    fixture.tracker.0.lock().unwrap().tickets[1].dispatchable = false;
    wait_for_predicate(|| !active_copy.exists(), "retry terminal workspace removal").await;
    assert!(capture.events(&active_ticket.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_timed_out" && entry["fields"]["hook"] == "before_remove"
    }));
    fixture.stop().await;

    // Verify terminal withdrawal with failing before_remove + timing-out after_run
    let (temp2, workspaces2, mut workflow2) = workspace_fixture(50, 1);
    let ticket2 = ticket("GH-616-withdraw", 1);
    let copy2 = workspaces2.path(&ticket2);
    workflow2.settings.hooks = HooksSettings {
        after_create: None,
        before_run: None,
        after_run: Some("sleep 30".into()),
        before_remove: Some("echo cleanup-err >&2; exit 8".into()),
        timeout_ms: 150,
    };
    let tracker2 = FakeTracker::default();
    tracker2.0.lock().unwrap().tickets = vec![ticket2.clone()];
    let mut fixture2 = Fixture::with_tracker(temp2, workspaces2, workflow2, tracker2, false);
    let run2 = timeout(Duration::from_secs(5), fixture2.launches.recv())
        .await
        .unwrap()
        .unwrap();
    fixture2.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    let mut stop2 = run2.stop;
    timeout(
        Duration::from_secs(5),
        stop2.wait_for(|requested| *requested),
    )
    .await
    .unwrap()
    .unwrap();
    run2.finish.send(Outcome::Cancelled).unwrap();
    wait_for_predicate(|| !copy2.exists(), "withdrawn workspace removal").await;
    assert!(capture.events(&ticket2.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_timed_out" && entry["fields"]["hook"] == "after_run"
    }));
    assert!(capture.events(&ticket2.id).iter().any(|entry| {
        entry["fields"]["event"] == "hook_failed" && entry["fields"]["hook"] == "before_remove"
    }));
    fixture2.stop().await;
}

#[tokio::test]
async fn reloading_workflow_reapplies_hooks_and_keeps_last_good_on_invalid_timeout() {
    let issue = ticket("GH-617-reload", 1);
    let (mut fixture, _) = Fixture::with_reload(vec![issue]);
    let trace = fixture._temp.path().join("reload-hooks.log");
    let root = fixture._temp.path().join("workspaces");
    let source = fixture._temp.path().join("source");

    let workflow_with_hooks = |version: &str, timeout_ms: i64| {
        format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $GITHUB_TEST_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: {}\n  source: {}\nhooks:\n  before_run: |\n    echo {version} >> '{}'\n  timeout_ms: {timeout_ms}\npolling:\n  interval_ms: 50\nagent:\n  max_retry_backoff_ms: 12000\n  max_turns: 1\n---\n{{{{ issue.description }}}}",
            root.display(),
            source.display(),
            trace.display()
        )
    };

    // First attempt launches before reload (no hooks configured yet)
    let first = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(!trace.exists());

    // Reload with valid hooks v1
    fixture.replace_workflow(&workflow_with_hooks("v1", 5_000));
    first.finish.send(Outcome::Completed).unwrap();
    let second = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(std::fs::read_to_string(&trace).unwrap(), "v1\n");

    // Attempt invalid reload (timeout_ms: 0) -> must keep v1 hooks
    fixture.replace_workflow(&workflow_with_hooks("v-invalid", 0));
    second.finish.send(Outcome::Completed).unwrap();
    // Wait a moment while dispatch is blocked by invalid workflow, then restore valid v2
    tokio::time::sleep(Duration::from_millis(120)).await;
    fixture.replace_workflow(&workflow_with_hooks("v2", 2_000));
    let third = timeout(Duration::from_secs(5), fixture.launches.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(std::fs::read_to_string(&trace).unwrap(), "v1\nv2\n");
    third.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}

fn edit_recovery(fixture: &Fixture, edit: impl FnOnce(&mut Value)) {
    let path = fixture.recovery_file();
    let mut snapshot: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    edit(&mut snapshot);
    std::fs::write(path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
}

#[tokio::test(start_paused = true)]
async fn restart_keeps_future_retry_and_dispatches_expired_retry_once() {
    let mut fixture = Fixture::new(vec![ticket("future", 1), ticket("expired", 2)]);
    let future = fixture.launch().await;
    assert_eq!(future.run.ticket.id, "future");
    future
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(100).await;
    let expired = fixture.launch().await;
    assert_eq!(expired.run.ticket.id, "expired");
    expired
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(0).await;
    edit_recovery(&fixture, |state| {
        let retries = state["retries"].as_array_mut().unwrap();
        assert_eq!(retries.len(), 2);
        let expired = retries
            .iter_mut()
            .find(|row| row["ticket"]["id"] == "expired")
            .unwrap();
        expired["due_at"] = json!("2020-01-01T00:00:00Z");
    });
    let (mut fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.ticket.id, "expired");
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"][0]["attempt"], 1);
    assert_eq!(state["retrying"].as_array().unwrap().len(), 1);
    assert_eq!(state["retrying"][0]["issue_id"], "future");
    assert_eq!(state["retrying"][0]["reason"], "fixture_retry");
    let delay_ms = state["retrying"][0]["delay_ms"].as_u64().unwrap();
    assert!(delay_ms > 500 && delay_ms <= 10_000, "delay_ms={delay_ms}");
    resumed.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(delay_ms - 500).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1_000).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.ticket.id, "future");
    resumed.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_keeps_due_order_for_overdue_retries() {
    let mut fixture = Fixture::new(vec![ticket("later", 1), ticket("earlier", 2)]);
    for id in ["later", "earlier"] {
        let launch = fixture.launch().await;
        assert_eq!(launch.run.ticket.id, id);
        launch
            .finish
            .send(Outcome::Transient("fixture_retry"))
            .unwrap();
        step(100).await;
    }
    edit_recovery(&fixture, |state| {
        let retries = state["retries"].as_array_mut().unwrap();
        retries.sort_by_key(|row| row["ticket"]["id"] != "later");
        retries[0]["due_at"] = json!("2020-01-02T00:00:00Z");
        retries[1]["due_at"] = json!("2020-01-01T00:00:00Z");
    });
    let (mut fixture, _) = fixture.reboot(|_| {}, None).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.ticket.id, "earlier");
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_restores_quota_before_launching_a_new_ticket() {
    let mut fixture = Fixture::new(vec![ticket("quota", 1)]);
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::minutes(1),
        )))
        .unwrap();
    step(0).await;
    fixture.tracker.0.lock().unwrap().tickets = vec![ticket("new", 1)];
    let (mut fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    step(0).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"].as_array().unwrap().len(), 1);
    assert_eq!(state["retrying"][0]["issue_id"], "new");
    assert_eq!(state["retrying"][0]["reason"], "agent_quota_wait");
    let delay_ms = state["retrying"][0]["delay_ms"].as_u64().unwrap();
    assert!(delay_ms > 500 && delay_ms <= 60_000, "delay_ms={delay_ms}");
    assert!(fixture.launches.try_recv().is_err());
    step(delay_ms - 500).await;
    assert!(fixture.launches.try_recv().is_err());
    step(1_000).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.agent_kind, AgentKind::Codex);
    assert_eq!(launch.run.ticket.id, "new");
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_revalidates_future_retries_for_closed_and_unrouted_tickets() {
    let mut fixture = Fixture::new(vec![ticket("closed", 1), ticket("unrouted", 2)]);
    let closed = fixture.launch().await;
    let closed_copy = closed.run.cwd;
    closed
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(100).await;
    let unrouted = fixture.launch().await;
    let unrouted_copy = unrouted.run.cwd;
    unrouted
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(0).await;
    {
        let mut tracker = fixture.tracker.0.lock().unwrap();
        tracker.tickets[0].state = "closed".into();
        tracker.tickets[1].labels.clear();
        // Force terminal cleanup to come from revalidating the saved retry.
        tracker.terminal_read_error = Some("fixture list unavailable");
    }
    let (fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    for _ in 0..2000 {
        if !closed_copy.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
        tokio::task::yield_now().await;
    }
    assert!(!closed_copy.exists());
    assert!(unrouted_copy.exists());
    step(10_100).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert!(state["retrying"].as_array().unwrap().is_empty());
    assert!(fixture.launches.is_empty());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_discards_retry_from_another_tracker_scope() {
    let capture = capture_logs();
    let mut fixture = Fixture::new(vec![ticket("same", 1)]);
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Transient("old_scope"))
        .unwrap();
    step(0).await;
    let (mut fixture, dashboard) = fixture
        .reboot(
            |workflow| {
                if let meloetta::workflow::Provider::GitHub(provider) =
                    &mut workflow.settings.tracker.provider
                {
                    provider.repository = "other/project".into();
                }
            },
            None,
        )
        .await;
    let launch = fixture.launch().await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"][0]["attempt"], 0);
    assert_eq!(fixture.tracker.0.lock().unwrap().refreshes, 0);
    assert!(String::from_utf8_lossy(&capture.0.lock().unwrap()).contains("tracker_scope_changed"));
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_revalidates_saved_retry_against_current_dependencies() {
    let mut fixture = Fixture::new(vec![ticket("dependent", 1)]);
    let launch = fixture.launch().await;
    let copy = launch.run.cwd;
    launch
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(0).await;

    {
        let mut state = fixture.tracker.0.lock().unwrap();
        let ticket = &mut state.tickets[0];
        ticket.blocked_by.push(Blocker {
            id: Some("901".into()),
            identifier: Some("GH-5".into()),
            state: Some("open".into()),
        });
        ticket.dispatchable = false;
        state.refreshes = 0;
    }

    let (mut fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    step(100).await;
    assert_eq!(fixture.tracker.0.lock().unwrap().refreshes, 1);
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert!(state["retrying"].as_array().unwrap().is_empty());
    assert!(fixture.launches.try_recv().is_err());
    assert!(copy.exists());

    {
        let mut state = fixture.tracker.0.lock().unwrap();
        state.tickets[0].blocked_by[0].state = Some("closed".into());
        state.tickets[0].dispatchable = true;
    }
    step(100).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.cwd, copy);
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"][0]["attempt"], 0);
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_recovers_valid_entry_despite_partial_state_and_refresh_error() {
    let capture = capture_logs();
    let mut second = ticket("second", 2);
    second.native_ref = Some(json!(1));
    let mut fixture = Fixture::new(vec![ticket("first", 1), second]);
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(100).await;
    let invalid = fixture.launch().await;
    assert_eq!(invalid.run.ticket.id, "second");
    invalid
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(0).await;
    edit_recovery(&fixture, |state| {
        let retries = state["retries"].as_array_mut().unwrap();
        let first = retries
            .iter_mut()
            .find(|row| row["ticket"]["id"] == "first")
            .unwrap();
        first["due_at"] = json!("2020-01-01T00:00:00Z");
        let second = retries
            .iter_mut()
            .find(|row| row["ticket"]["id"] == "second")
            .unwrap();
        second["ticket"]
            .as_object_mut()
            .unwrap()
            .remove("native_ref");
        retries.insert(0, json!({"ticket": {"id": "incomplete"}}));
        state.as_object_mut().unwrap().remove("quotas");
    });
    fixture.tracker.0.lock().unwrap().fail_refresh_for = Some("first".into());
    let (mut fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    let fresh = fixture.launch().await;
    assert_eq!(fresh.run.ticket.id, "second");
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"][0]["attempt"], 0);
    fresh.finish.send(Outcome::Permanent("fixture")).unwrap();
    step(0).await;
    assert!(fixture.launches.is_empty());
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["issue_id"], "first");
    step(100).await;
    assert!(fixture.launches.is_empty());
    fixture.tracker.0.lock().unwrap().fail_refresh_for = None;
    step(10_000).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.ticket.id, "first");
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("invalid_record"));
    assert!(logs.contains("invalid_tracker_reference"));
    assert!(logs.contains("recovery_refresh_failed"));
}

#[tokio::test(start_paused = true)]
async fn restart_recovers_interrupted_attempt_from_its_copy() {
    let mut fixture = Fixture::new(vec![ticket("first", 1)]);
    let interrupted = fixture.launch().await;
    let copy = interrupted.run.cwd;
    std::fs::write(copy.join("sample.txt"), "interrupted work").unwrap();
    fixture.task.abort();
    interrupted.finish.send(Outcome::Cancelled).unwrap();
    let (mut fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    let launch = fixture.launch().await;
    assert_eq!(launch.run.cwd, copy);
    assert_eq!(
        std::fs::read_to_string(copy.join("sample.txt")).unwrap(),
        "interrupted work"
    );
    assert!(
        launch
            .run
            .prompt
            .contains("Reprends la tentative à partir de la copie existante.")
    );
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"].as_array().unwrap().len(), 1);
    assert_eq!(state["running"][0]["attempt"], 1);
    assert_eq!(state["running"][0]["resume_reason"], "attempt_interrupted");
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

async fn queue_review_before_restart(
    repository: Option<&str>,
    automatic: Option<meloetta::workflow::AutomaticReviewSettings>,
) -> (Fixture, meloetta::workflow::GitHubPublishSettings) {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    let publication = meloetta::workflow::GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: repository.map(str::to_owned),
        base: "main".into(),
        review: Some(meloetta::workflow::GitHubReviewSettings {
            automatic,
            label: Some("meloetta".into()),
            status: None,
            workflow: "nix.yml".into(),
        }),
        blocked: None,
    };
    workflow.settings.github_publish = Some(publication.clone());
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);
    let active = fixture.launch().await;
    active
        .events
        .send(SessionEvent::TrackReview {
            key: active.run.key,
            target: review_target(),
        })
        .unwrap();
    active.finish.send(Outcome::Completed).unwrap();
    step(0).await;
    (fixture, publication)
}

#[tokio::test(start_paused = true)]
async fn restart_resumes_review_of_the_same_publication() {
    let (fixture, publication) = queue_review_before_restart(Some("test/rotom"), None).await;
    let tracker = fixture.tracker.clone();
    let checks = Arc::new(Mutex::new(VecDeque::from([ReviewCheck {
        outcome: ReviewOutcome::Ready,
        ci: None,
    }])));
    let (fixture, dashboard) = fixture
        .reboot(
            |workflow| workflow.settings.github_publish = Some(publication),
            Some(FakeReview {
                tracker,
                checks: checks.clone(),
                base_syncs: Arc::new(Mutex::new(0)),
                ready: Arc::default(),
            }),
        )
        .await;
    step(0).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["reason"], "ci_waiting");
    let delay_ms = state["retrying"][0]["delay_ms"].as_u64().unwrap();
    assert!(delay_ms > 500 && delay_ms <= 30_000, "delay_ms={delay_ms}");
    step(delay_ms - 500).await;
    assert_eq!(checks.lock().unwrap().len(), 1);
    step(1_000).await;
    assert!(checks.lock().unwrap().is_empty());
    assert!(fixture.launches.is_empty());
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn restart_discards_publication_context_when_the_destination_changes() {
    let (fixture, mut publication) = queue_review_before_restart(Some("test/rotom"), None).await;
    edit_recovery(&fixture, |state| {
        state["retries"][0]["due_at"] = json!("2020-01-01T00:00:00Z");
    });
    publication.repository = Some("test/other".into());
    let (mut fixture, dashboard) = fixture
        .reboot(
            |workflow| workflow.settings.github_publish = Some(publication),
            None,
        )
        .await;
    let launch = fixture.launch().await;
    assert!(
        launch
            .run
            .prompt
            .contains("Reprends la tentative à partir de la copie existante.")
    );
    assert!(
        !launch
            .run
            .prompt
            .contains("appelle github_handoff directement")
    );
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(
        state["running"][0]["resume_reason"],
        "review_configuration_changed"
    );
    launch.finish.send(Outcome::Permanent("fixture")).unwrap();
    fixture.stop().await;
}

async fn post_retry(router: &Router, path: &str, body: &str) -> (axum::http::StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header(axum::http::header::HOST, "127.0.0.1:8080")
                .header(axum::http::header::ORIGIN, "http://127.0.0.1:8080")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn launch_two(fixture: &mut Fixture, first_id: &str, second_id: &str) -> (Launch, Launch) {
    let a = fixture.launch().await;
    let b = fixture.launch().await;
    if a.run.ticket.identifier == first_id {
        assert_eq!(b.run.ticket.identifier, second_id);
        (a, b)
    } else {
        assert_eq!(a.run.ticket.identifier, second_id);
        assert_eq!(b.run.ticket.identifier, first_id);
        (b, a)
    }
}

#[tokio::test(start_paused = true)]
async fn operator_retry_unblocks_permanent_failure_without_interrupting_active_run_or_metrics() {
    let capture = capture_logs();
    let (mut fixture, dashboard) = Fixture::concurrent(
        vec![ticket("GH-1", 1), ticket("GH-2", 2)],
        "  max_concurrent_agents: 2",
    );
    let (first, second) = launch_two(&mut fixture, "GH-1", "GH-2").await;

    let _ = first.events.send(SessionEvent::Metrics {
        key: first.run.key,
        usage: TokenUsage {
            input_tokens: Some(120),
            output_tokens: Some(30),
            total_tokens: Some(150),
        },
        rate_limits: None,
    });
    step(50).await;
    first
        .finish
        .send(Outcome::Permanent("antigravity_permission_denied"))
        .unwrap();
    step(10).await;

    let detail_blocked = dashboard_json(&dashboard, "/api/v1/GH-1").await;
    assert_eq!(detail_blocked["retryable"], true);
    assert_eq!(detail_blocked["last_result"]["event"], "failed");
    let detail_running = dashboard_json(&dashboard, "/api/v1/GH-2").await;
    assert_eq!(detail_running["retryable"], false);

    // Retrying an active ticket returns 409 Conflict without interrupting it
    let (status, conflict) = post_retry(&dashboard, "/api/v1/GH-2/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(conflict["error"]["code"], "issue_already_running");
    assert!(!*second.stop.borrow());

    // Retrying an unknown ticket returns 404 Not Found
    let (status, missing) = post_retry(&dashboard, "/api/v1/GH-404/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(missing["error"]["code"], "issue_not_found");

    // Retrying the permanently blocked ticket succeeds and relaunches immediately
    let (status, accepted) = post_retry(&dashboard, "/api/v1/GH-1/retry", "{}").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    assert_eq!(accepted["queued"], true);
    assert_eq!(accepted["issue_identifier"], "GH-1");
    assert_eq!(accepted["previous_state"], "blocked");
    assert_eq!(accepted["cleared_local_handoff"], false);

    let relaunched = fixture.launch().await;
    assert_eq!(relaunched.run.ticket.identifier, "GH-1");
    assert!(!*second.stop.borrow());

    let snapshot = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(snapshot["counts"]["running"], 2);
    assert_eq!(snapshot["agent_totals"]["total_tokens"], 150);

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(logs.lines().any(|line| {
        serde_json::from_str::<Value>(line).is_ok_and(|entry| {
            entry["fields"]["event"] == "operator_retry_requested"
                && entry["fields"]["issue_identifier"] == "GH-1"
                && entry["fields"]["previous_state"] == "blocked"
        })
    }));

    relaunched.finish.send(Outcome::Permanent("done")).unwrap();
    second.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn operator_retry_advances_scheduled_retry_clears_local_handoff_and_rejects_published() {
    let (mut fixture, dashboard) = Fixture::concurrent(
        vec![ticket("GH-10", 1), ticket("GH-11", 2)],
        "  max_concurrent_agents: 2",
    );
    let (first, published) = launch_two(&mut fixture, "GH-10", "GH-11").await;

    // Published (HandedOff) ticket is not retryable -> 409 issue_not_retryable
    published.finish.send(Outcome::HandedOff).unwrap();
    // Transient failure schedules retry in 10s
    first
        .finish
        .send(Outcome::Transient("agent_turn_failed"))
        .unwrap();
    step(10).await;

    let pub_detail = dashboard_json(&dashboard, "/api/v1/GH-11").await;
    assert_eq!(pub_detail["retryable"], false);
    let (status, body) = post_retry(&dashboard, "/api/v1/GH-11/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "issue_not_retryable");

    // Scheduled retry is advanced immediately (well before 10s backoff)
    let retry_detail = dashboard_json(&dashboard, "/api/v1/GH-10").await;
    assert_eq!(retry_detail["retryable"], true);
    let (status, accepted) = post_retry(&dashboard, "/api/v1/GH-10/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    assert_eq!(accepted["previous_state"], "retrying");

    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.identifier, "GH-10");

    // Finish with local handoff -> marker written on disk
    second.finish.send(Outcome::LocalHandoff).unwrap();
    step(10).await;
    let marker = second.run.cwd.join(".git/meloetta-local-handoff");
    assert!(marker.is_file());
    let handoff_detail = dashboard_json(&dashboard, "/api/v1/GH-10").await;
    assert_eq!(handoff_detail["retryable"], true);
    assert_eq!(handoff_detail["last_result"]["event"], "local_handoff");

    // Opting out of clearing marker keeps it blocked with 409
    let (status, kept) = post_retry(
        &dashboard,
        "/api/v1/GH-10/retry",
        r#"{"clear_local_handoff":false}"#,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(kept["error"]["code"], "issue_not_retryable");
    assert!(marker.is_file());

    // Default operator retry removes marker safely and relaunches
    let (status, cleared) = post_retry(&dashboard, "/api/v1/GH-10/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    assert_eq!(cleared["previous_state"], "local_handoff");
    assert_eq!(cleared["cleared_local_handoff"], true);
    assert!(!marker.exists());

    let third = fixture.launch().await;
    assert_eq!(third.run.ticket.identifier, "GH-10");
    third.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn operator_retry_respects_eligibility_blocked_by_concurrency_and_quotas() {
    // 1. Ineligible (blocked_by / dispatchable=false) and terminal tickets are not dispatched
    let (mut fixture, dashboard) = Fixture::concurrent(
        vec![ticket("GH-20", 1), ticket("GH-21", 2)],
        "  max_concurrent_agents: 2",
    );
    let (t20, t21) = launch_two(&mut fixture, "GH-20", "GH-21").await;
    let t21_cwd = t21.run.cwd.clone();
    t20.finish.send(Outcome::Permanent("perm")).unwrap();
    t21.finish.send(Outcome::Permanent("perm")).unwrap();
    step(10).await;

    {
        let mut state = fixture.tracker.0.lock().unwrap();
        // GH-20 now has an active blocker (dispatchable = false)
        state.tickets[0].dispatchable = false;
        state.tickets[0].blocked_by = vec![Blocker {
            id: Some("999".into()),
            identifier: Some("GH-999".into()),
            state: Some("open".into()),
        }];
        // GH-21 is closed (terminal)
        state.tickets[1].state = "closed".into();
    }

    let (status, _) = post_retry(&dashboard, "/api/v1/GH-20/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    let (status, _) = post_retry(&dashboard, "/api/v1/GH-21/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    step(50).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(!t21_cwd.exists());
    let detail_20 = dashboard_json(&dashboard, "/api/v1/GH-20").await;
    assert_eq!(detail_20["retryable"], false);
    assert_eq!(detail_20["last_event"]["event"], "retry_withdrawn");
    fixture.stop().await;

    // 2. Concurrency limit is respected without interrupting the active attempt
    let (mut fixture, dashboard) = Fixture::concurrent(
        vec![ticket("GH-30", 1), ticket("GH-31", 2)],
        "  max_concurrent_agents: 1",
    );
    let t30 = fixture.launch().await;
    assert_eq!(t30.run.ticket.identifier, "GH-30");
    t30.finish.send(Outcome::Permanent("perm")).unwrap();
    step(110).await;
    let t31 = fixture.launch().await;
    assert_eq!(t31.run.ticket.identifier, "GH-31");

    let (status, _) = post_retry(&dashboard, "/api/v1/GH-30/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    step(50).await;
    assert!(!*t31.stop.borrow());
    assert!(fixture.launches.try_recv().is_err());
    let detail_30 = dashboard_json(&dashboard, "/api/v1/GH-30").await;
    assert_eq!(detail_30["retry"]["reason"], "slot_unavailable");
    assert_eq!(detail_30["retryable"], true);

    t31.finish.send(Outcome::Permanent("done")).unwrap();
    step(10).await;
    let (status, _) = post_retry(&dashboard, "/api/v1/GH-30/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    let t30_again = fixture.launch().await;
    assert_eq!(t30_again.run.ticket.identifier, "GH-30");
    t30_again.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;

    // 3. Agent quota cooldown is respected even when operator requests retry
    let (mut fixture, dashboard) =
        Fixture::concurrent(vec![ticket("GH-40", 1)], "  max_concurrent_agents: 1");
    let t40 = fixture.launch().await;
    t40.finish.send(Outcome::QuotaExhausted(None)).unwrap();
    step(20).await;
    let detail_40 = dashboard_json(&dashboard, "/api/v1/GH-40").await;
    assert_eq!(detail_40["retry"]["reason"], "agent_quota_wait");

    let (status, _) = post_retry(&dashboard, "/api/v1/GH-40/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    step(100).await;
    // Still blocked by 10s quota cooldown
    assert!(fixture.launches.try_recv().is_err());
    let detail_40_still_waiting = dashboard_json(&dashboard, "/api/v1/GH-40").await;
    assert_eq!(
        detail_40_still_waiting["retry"]["reason"],
        "agent_quota_wait"
    );

    // Once quota expires, ticket launches cleanly
    step(10_100).await;
    let t40_after_quota = fixture.launch().await;
    assert_eq!(t40_after_quota.run.ticket.identifier, "GH-40");
    t40_after_quota
        .finish
        .send(Outcome::Permanent("done"))
        .unwrap();
    fixture.stop().await;

    // 4. Fixing a broken WORKFLOW.md prompt template and clicking retry reloads and launches immediately
    let (temp, workspaces, _) = workspace_fixture(60_000, 1);
    let workflow_path = temp.path().join("WORKFLOW.md");
    let original = std::fs::read_to_string(&workflow_path).unwrap();
    let broken = original.replace("{{ issue.description }}", "{{ unknown_var }}");
    std::fs::write(&workflow_path, &broken).unwrap();
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("GH-50", 1)];
    let (launch_tx, mut launches) = mpsc::unbounded_channel();
    let ws = workspaces.clone();
    let tr = tracker.clone();
    let mut runner = Orchestrator::from_workflow(workflow_path.clone(), move |_| {
        Ok((
            ws.clone(),
            tr.clone(),
            FakeAgent {
                launches: launch_tx.clone(),
                announce_session: false,
                review: None,
            },
        ))
    })
    .unwrap();
    let dashboard = runner.enable_dashboard().router();
    let (shutdown, stop) = watch::channel(false);
    let task = tokio::spawn(runner.run(stop));
    step(10).await;
    let detail_50 = dashboard_json(&dashboard, "/api/v1/GH-50").await;
    assert_eq!(detail_50["last_result"]["reason"], "prompt_render_failed");
    assert_eq!(detail_50["retryable"], true);

    std::fs::write(&workflow_path, &original).unwrap();
    let (status, accepted) = post_retry(&dashboard, "/api/v1/GH-50/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    assert_eq!(accepted["previous_state"], "blocked");
    let recovered = wait_for_launch(&mut launches).await;
    assert_eq!(recovered.run.ticket.identifier, "GH-50");
    recovered.finish.send(Outcome::Permanent("done")).unwrap();
    shutdown.send(true).unwrap();
    task.await.unwrap();
}

#[derive(Clone, Default)]
struct BlockedSink {
    reports: Arc<Mutex<Vec<(String, meloetta::agent::BlockedReport)>>>,
    fail: Arc<Mutex<Option<String>>>,
}

struct BlockedRecordingAgent {
    inner: FakeAgent,
    sink: BlockedSink,
}

impl Agent for BlockedRecordingAgent {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        self.inner.supports_publication(kind)
    }

    async fn ready_reviews(&self) -> Result<Vec<ReadyReview>, String> {
        self.inner.ready_reviews().await
    }

    async fn check_ready_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        reactivating: bool,
    ) -> ReviewOutcome {
        self.inner
            .check_ready_review(ticket, cwd, target, reactivating)
            .await
    }

    async fn reactivate_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        conflict: Option<&MergeConflict>,
    ) -> Result<bool, ReviewOutcome> {
        self.inner
            .reactivate_review(ticket, cwd, target, conflict)
            .await
    }

    async fn follow_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        self.inner.follow_review(ticket, cwd, target).await
    }

    async fn sync_review_base(
        &self,
        cwd: &Path,
        conflict: &MergeConflict,
    ) -> Result<String, String> {
        self.inner.sync_review_base(cwd, conflict).await
    }

    async fn report_blocked(
        &self,
        ticket: &Ticket,
        report: &meloetta::agent::BlockedReport,
    ) -> Result<(), String> {
        self.sink
            .reports
            .lock()
            .unwrap()
            .push((ticket.identifier.clone(), report.clone()));
        if let Some(error) = self.sink.fail.lock().unwrap().clone() {
            return Err(error);
        }
        Ok(())
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        self.inner.run(run, stop, events)
    }
}

#[tokio::test(start_paused = true)]
async fn permanent_failure_reports_blocked_when_enabled_and_skips_when_disabled() {
    use meloetta::workflow::{GitHubBlockedSettings, GitHubPublishSettings};

    // 1. Without github_publish.blocked, permanent failure does not invoke report_blocked.
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.github_publish = Some(GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: None,
        blocked: None,
    });
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let (tx, mut launches) = mpsc::unbounded_channel();
    let sink = BlockedSink::default();
    let orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker,
        BlockedRecordingAgent {
            inner: FakeAgent {
                launches: tx,
                announce_session: false,
                review: None,
            },
            sink: sink.clone(),
        },
    );
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));
    let launch = wait_for_launch(&mut launches).await;
    launch
        .finish
        .send(Outcome::Permanent("antigravity_permission_denied"))
        .unwrap();
    step(150).await;
    assert!(sink.reports.lock().unwrap().is_empty());
    let _ = shutdown.send(true);
    task.await.unwrap();

    // 2. With github_publish.blocked configured, Outcome::Permanent reports agent, reason and sanitized excerpt,
    //    whereas Outcome::HandedOff does not report and blocked-labeled tickets are never dispatched.
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.agent.max_concurrent_agents = 2;
    workflow.settings.github_publish = Some(GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: None,
        blocked: Some(GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: true,
        }),
    });
    let mut already_blocked = ticket("GH-3", 3);
    already_blocked.labels.push("meloetta-blocked".into());
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1), ticket("GH-2", 2), already_blocked],
        ..State::default()
    })));
    let (tx, mut launches) = mpsc::unbounded_channel();
    let sink = BlockedSink::default();
    let orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker,
        BlockedRecordingAgent {
            inner: FakeAgent {
                launches: tx,
                announce_session: false,
                review: None,
            },
            sink: sink.clone(),
        },
    );
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));
    let a = wait_for_launch(&mut launches).await;
    let b = wait_for_launch(&mut launches).await;
    let (first, second) = if a.run.ticket.identifier == "GH-1" {
        (a, b)
    } else {
        (b, a)
    };
    assert_eq!(first.run.ticket.identifier, "GH-1");
    assert_eq!(second.run.ticket.identifier, "GH-2");
    assert!(launches.try_recv().is_err());

    let _ = first.events.send(SessionEvent::activity_summary(
        first.run.key,
        None,
        "Refused command with MELOETTA_GITHUB_TOKEN=ghp_secret123456".into(),
    ));
    step(10).await;
    first
        .finish
        .send(Outcome::Permanent("antigravity_permission_denied"))
        .unwrap();
    second.finish.send(Outcome::HandedOff).unwrap();
    step(150).await;

    let reports = sink.reports.lock().unwrap().clone();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].0, "GH-1");
    assert_eq!(reports[0].1.agent_kind, Some(AgentKind::Antigravity));
    assert_eq!(reports[0].1.reason, "antigravity_permission_denied");
    let excerpt = reports[0].1.excerpt.as_deref().unwrap();
    assert!(excerpt.contains("MELOETTA_GITHUB_TOKEN=[REDACTED]"));
    assert!(!excerpt.contains("ghp_secret123456"));
    let _ = shutdown.send(true);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn attempt_diagnostic_is_shared_by_the_log_dashboard_and_blocked_report() {
    use meloetta::{
        agent::SecretRedactor,
        workflow::{GitHubBlockedSettings, GitHubPublishSettings},
    };

    const DENIED: &str = "diagnostic-permission-denied";
    const TRANSIENT: &str = "diagnostic-transient-failure";
    const HANDED_OFF: &str = "diagnostic-handed-off";

    // A thread-local subscriber can miss attempt_finished during parallel tests.
    let capture = capture_logs();
    tracing::callsite::rebuild_interest_cache();
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.kind = AgentKind::Antigravity;
    workflow.settings.agent.max_consecutive_failures = Some(1);
    workflow.settings.agent.max_concurrent_agents = 3;
    workflow.settings.github_publish = Some(GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: None,
        blocked: Some(GitHubBlockedSettings {
            label: None,
            status: None,
            comment: true,
        }),
    });
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![
            ticket(DENIED, 1),
            ticket(TRANSIENT, 2),
            ticket(HANDED_OFF, 3),
        ],
        ..State::default()
    })));
    let (tx, mut launches) = mpsc::unbounded_channel();
    let sink = BlockedSink::default();
    let mut orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker,
        BlockedRecordingAgent {
            inner: FakeAgent {
                launches: tx,
                announce_session: false,
                review: None,
            },
            sink: sink.clone(),
        },
    );
    let dashboard = orchestrator.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));
    let secrets = SecretRedactor::new(["opaque!credential@value".into()]);
    let long_detail = format!("{} opaque!credential@value", "é".repeat(494));
    let long_expected = format!("{} [RED…", "é".repeat(494));
    for _ in 0..3 {
        let launch = wait_for_launch(&mut launches).await;
        let key = launch.run.key;
        launch
            .events
            .send(SessionEvent::Started {
                key,
                session_id: format!("agent-{key}"),
            })
            .unwrap();
        launch
            .events
            .send(SessionEvent::activity_summary(
                key,
                None,
                "Résumé générique".into(),
            ))
            .unwrap();
        let outcome = match launch.run.ticket.identifier.as_str() {
            DENIED => Outcome::Permanent("antigravity_permission_denied")
                .with_detail(secrets.excerpt("opaque!credential@value")),
            TRANSIENT => Outcome::Transient("antigravity_diagnostic_error")
                .with_detail(secrets.excerpt(&long_detail)),
            HANDED_OFF => Outcome::HandedOff,
            identifier => panic!("unexpected ticket {identifier}"),
        };
        launch.finish.send(outcome).unwrap();
    }
    step(150).await;

    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(!logs.contains("opaque!"));
    let transient_events = capture.events(TRANSIENT);
    let blocked_event = transient_events
        .iter()
        .map(|entry| &entry["fields"])
        .find(|fields| fields["event"] == "attempt_blocked")
        .expect("missing attempt_blocked for the transient failure");
    assert_eq!(blocked_event["issue_identifier"], TRANSIENT);
    assert_eq!(blocked_event["error_detail"], long_expected);
    let reports = sink.reports.lock().unwrap().clone();
    assert_eq!(reports.len(), 2);

    for (identifier, reason, expected) in [
        (DENIED, "antigravity_permission_denied", "[REDACTED]"),
        (TRANSIENT, "max_failures_reached", long_expected.as_str()),
    ] {
        let events = capture.events(identifier);
        let fields = events
            .iter()
            .map(|entry| &entry["fields"])
            .find(|fields| fields["event"] == "attempt_finished")
            .unwrap_or_else(|| {
                let event_names = events
                    .iter()
                    .filter_map(|entry| entry["fields"]["event"].as_str())
                    .collect::<Vec<_>>();
                panic!("missing attempt_finished for {identifier}; events={event_names:?}");
            });
        assert_eq!(fields["issue_identifier"], identifier);
        assert!(fields["session_id"].as_str().unwrap().starts_with("agent-"));
        assert_eq!(fields["error_detail"], expected);

        let detail = dashboard_json(&dashboard, &format!("/api/v1/{identifier}")).await;
        assert_eq!(detail["last_error"], expected);
        assert_eq!(detail["last_result"]["reason"], reason);
        assert!(!detail.to_string().contains("opaque!"));

        let report = &reports
            .iter()
            .find(|(ticket, _)| ticket == identifier)
            .unwrap()
            .1;
        assert_eq!(report.reason, reason);
        assert_eq!(report.excerpt.as_deref(), Some(expected));
    }
    let success = dashboard_json(&dashboard, &format!("/api/v1/{HANDED_OFF}")).await;
    assert_eq!(success.get("last_error"), Some(&Value::Null));
    let _ = shutdown.send(true);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn blocked_report_api_error_logs_warning_and_keeps_orchestrating() {
    use meloetta::workflow::{GitHubBlockedSettings, GitHubPublishSettings};

    let log = tempfile::NamedTempFile::new().unwrap();
    let _subscriber = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .json()
            .with_writer(Arc::new(log.reopen().unwrap()))
            .finish(),
    );
    let (_temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.github_publish = Some(GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: None,
        blocked: Some(GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: true,
        }),
    });
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1), ticket("GH-2", 2)],
        ..State::default()
    })));
    let (tx, mut launches) = mpsc::unbounded_channel();
    let sink = BlockedSink::default();
    *sink.fail.lock().unwrap() = Some("GitHub returned HTTP 503".into());
    let orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker,
        BlockedRecordingAgent {
            inner: FakeAgent {
                launches: tx,
                announce_session: false,
                review: None,
            },
            sink: sink.clone(),
        },
    );
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));
    let first = wait_for_launch(&mut launches).await;
    assert_eq!(first.run.ticket.identifier, "GH-1");
    first
        .finish
        .send(Outcome::Permanent("agent_turn_failed"))
        .unwrap();

    // Despite the blocked report error, GH-1 stays blocked and GH-2 is dispatched next.
    step(100).await;
    let second = wait_for_launch(&mut launches).await;
    assert_eq!(second.run.ticket.identifier, "GH-2");
    second.finish.send(Outcome::HandedOff).unwrap();
    step(150).await;

    let logs = std::fs::read_to_string(log.path()).unwrap();
    assert!(logs.contains("blocked_report_failed"), "{logs}");
    assert!(logs.contains("GitHub returned HTTP 503"), "{logs}");
    assert_eq!(sink.reports.lock().unwrap().len(), 1);
    let _ = shutdown.send(true);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn review_blocked_reports_and_hot_reload_of_blocked_preserves_ci_waiting() {
    let (temp, _, _) = workspace_fixture(100, 1);
    let root = temp.path().join("workspaces");
    let source = temp.path().join("source");
    let workflow_path = temp.path().join("WORKFLOW.md");
    let base_workflow = format!(
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [meloetta]\ngithub_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\npolling:\n  interval_ms: 100\nworkspace:\n  root: {}\n  source: {}\nagent:\n  max_concurrent_agents: 1\n---\n",
        root.display(),
        source.display(),
    );
    std::fs::write(&workflow_path, &base_workflow).unwrap();

    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let checks = Arc::new(Mutex::new(VecDeque::from([ReviewCheck {
        outcome: ReviewOutcome::Blocked,
        ci: None,
    }])));
    let sink = BlockedSink::default();
    let (tx, mut launches) = mpsc::unbounded_channel();
    let tracker_for_config = tracker.clone();
    let checks_for_config = checks.clone();
    let sink_for_config = sink.clone();
    let orchestrator = Orchestrator::from_workflow(workflow_path.clone(), move |workflow| {
        let workspaces = Workspaces::new(
            &workflow.settings.workspace.root,
            &workflow.settings.workspace.source,
        )
        .map_err(|error| error.to_string())?;
        Ok((
            workspaces,
            tracker_for_config.clone(),
            BlockedRecordingAgent {
                inner: FakeAgent {
                    launches: tx.clone(),
                    announce_session: false,
                    review: Some(FakeReview {
                        tracker: tracker_for_config.clone(),
                        checks: checks_for_config.clone(),
                        base_syncs: Arc::new(Mutex::new(0)),
                        ready: Arc::default(),
                    }),
                },
                sink: sink_for_config.clone(),
            },
        ))
    })
    .unwrap();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));
    let launch = wait_for_launch(&mut launches).await;
    let target = ReviewTarget {
        number: 42,
        pull_url: "https://github.com/test/project/pull/42".into(),
        commit: "a".repeat(40),
    };
    let _ = launch.events.send(SessionEvent::TrackReview {
        key: launch.run.key,
        target,
    });
    launch.finish.send(Outcome::Completed).unwrap();
    step(100).await;

    // Hot-reload workflow to enable github_publish.blocked while ci_waiting is pending.
    let updated = base_workflow.replace(
        "  review:\n    label: meloetta\n    workflow: nix.yml\n",
        "  review:\n    label: meloetta\n    workflow: nix.yml\n  blocked:\n    label: meloetta-blocked\n    comment: true\n",
    );
    std::fs::write(&workflow_path, updated).unwrap();
    step(100).await;

    // Advance past CI poll interval: ci_waiting must remain intact (not reset) and observe ReviewOutcome::Blocked.
    step(31_000).await;
    let reports = sink.reports.lock().unwrap().clone();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].0, "GH-1");
    assert_eq!(reports[0].1.agent_kind, None);
    assert_eq!(reports[0].1.reason, "review_pull_blocked");
    assert_eq!(
        reports[0].1.excerpt.as_deref(),
        Some("https://github.com/test/project/pull/42")
    );
    assert!(launches.try_recv().is_err());
    let _ = shutdown.send(true);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn transient_failures_stop_at_max_consecutive_failures_and_report_blocked() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.max_consecutive_failures = Some(3);
    workflow.settings.agent.max_retry_backoff_ms = 1_000;
    workflow.settings.github_publish = Some(meloetta::workflow::GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: None,
        blocked: Some(meloetta::workflow::GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: true,
        }),
    });
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let sink = BlockedSink::default();
    let (tx, mut launches) = mpsc::unbounded_channel();
    let mut orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker,
        BlockedRecordingAgent {
            inner: FakeAgent {
                launches: tx,
                announce_session: false,
                review: None,
            },
            sink: sink.clone(),
        },
    );
    let dashboard = orchestrator.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));

    for attempt in 1..=3 {
        let launch = wait_for_launch(&mut launches).await;
        if attempt == 3 {
            let _ = launch.events.send(SessionEvent::Activity {
                key: launch.run.key,
                step: None,
                turn_summary: Some("recurring test failure".into()),
            });
            step(10).await;
        }
        launch
            .finish
            .send(Outcome::Transient("agent_turn_timeout"))
            .unwrap();
        step(100).await;
        if attempt < 3 {
            let state = dashboard_json(&dashboard, "/api/v1/state").await;
            assert_eq!(state["retrying"][0]["reason"], "agent_turn_timeout");
            assert!(sink.reports.lock().unwrap().is_empty());
            step(1_100).await;
        }
    }

    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["counts"]["running"], 0);
    assert_eq!(state["counts"]["retrying"], 0);
    assert_eq!(state["issues"][0]["last_result"]["event"], "failed");
    assert_eq!(
        state["issues"][0]["last_result"]["reason"],
        "max_failures_reached"
    );
    let reports = sink.reports.lock().unwrap().clone();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].0, "GH-1");
    assert_eq!(reports[0].1.agent_kind, Some(AgentKind::Codex));
    assert_eq!(reports[0].1.reason, "max_failures_reached");
    assert_eq!(
        reports[0].1.excerpt.as_deref(),
        Some("recurring test failure")
    );

    step(10_000).await;
    assert!(launches.try_recv().is_err());
    let _ = shutdown.send(true);
    task.await.unwrap();
    drop(temp);

    // Limit of 1 stops immediately on the very first transient failure.
    let (temp_one, workspaces_one, mut workflow_one) = workspace_fixture(100, 1);
    workflow_one.settings.agent.max_consecutive_failures = Some(1);
    let tracker_one = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-2", 1)],
        ..State::default()
    })));
    let (tx_one, mut launches_one) = mpsc::unbounded_channel();
    let mut orchestrator_one = Orchestrator::new(
        workflow_one,
        workspaces_one,
        tracker_one,
        FakeAgent {
            launches: tx_one,
            announce_session: false,
            review: None,
        },
    );
    let dashboard_one = orchestrator_one.enable_dashboard().router();
    let (shutdown_one, receiver_one) = watch::channel(false);
    let task_one = tokio::spawn(orchestrator_one.run(receiver_one));
    let first = wait_for_launch(&mut launches_one).await;
    first
        .finish
        .send(Outcome::Transient("agent_stalled"))
        .unwrap();
    step(500).await;
    let state_one = dashboard_json(&dashboard_one, "/api/v1/state").await;
    assert_eq!(
        state_one["issues"][0]["last_result"]["reason"],
        "max_failures_reached"
    );
    step(20_000).await;
    assert!(launches_one.try_recv().is_err());
    let _ = shutdown_one.send(true);
    task_one.await.unwrap();
    drop(temp_one);

    // Absent limit retains unlimited retries beyond 3 consecutive transient failures.
    let (temp_unlimited, workspaces_unlimited, mut workflow_unlimited) = workspace_fixture(100, 1);
    workflow_unlimited.settings.agent.max_consecutive_failures = None;
    workflow_unlimited.settings.agent.max_retry_backoff_ms = 500;
    let tracker_unlimited = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-3", 1)],
        ..State::default()
    })));
    let harness_unlimited = Fixture::with_tracker(
        temp_unlimited,
        workspaces_unlimited,
        workflow_unlimited,
        tracker_unlimited,
        false,
    );
    let mut harness_unlimited = harness_unlimited;
    for _ in 0..4 {
        let launch = harness_unlimited.launch().await;
        launch
            .finish
            .send(Outcome::Transient("agent_turn_timeout"))
            .unwrap();
        step(0).await;
        step(700).await;
    }
    let fifth = harness_unlimited.launch().await;
    fifth.finish.send(Outcome::Permanent("stop_test")).unwrap();
    harness_unlimited.stop().await;
}

#[tokio::test(start_paused = true)]
async fn ci_failures_and_mixed_failures_respect_max_consecutive_failures() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.max_consecutive_failures = Some(3);
    workflow.settings.agent.max_retry_backoff_ms = 1_000;
    workflow.settings.github_publish = Some(meloetta::workflow::GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: Some(meloetta::workflow::GitHubReviewSettings {
            automatic: None,
            label: Some("meloetta".into()),
            status: None,
            workflow: "nix.yml".into(),
        }),
        blocked: Some(meloetta::workflow::GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: true,
        }),
    });
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let run_url_1 = "https://github.com/test/project/actions/runs/101";
    let run_url_2 = "https://github.com/test/project/actions/runs/102";
    let checks = Arc::new(Mutex::new(VecDeque::from([
        ReviewCheck {
            outcome: ReviewOutcome::Waiting,
            ci: Some(CiObservation {
                status: CiStatus::Pending,
                observed_at: time::OffsetDateTime::now_utc(),
                run_url: Some(run_url_1.into()),
            }),
        },
        ReviewCheck {
            outcome: ReviewOutcome::Unavailable,
            ci: None,
        },
        ReviewCheck {
            outcome: ReviewOutcome::Failed,
            ci: Some(CiObservation {
                status: CiStatus::Failed,
                observed_at: time::OffsetDateTime::now_utc(),
                run_url: Some(run_url_1.into()),
            }),
        },
        ReviewCheck {
            outcome: ReviewOutcome::Failed,
            ci: Some(CiObservation {
                status: CiStatus::Failed,
                observed_at: time::OffsetDateTime::now_utc(),
                run_url: Some(run_url_2.into()),
            }),
        },
    ])));
    let sink = BlockedSink::default();
    let (tx, mut launches) = mpsc::unbounded_channel();
    let mut orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker.clone(),
        BlockedRecordingAgent {
            inner: FakeAgent {
                launches: tx,
                announce_session: false,
                review: Some(FakeReview {
                    tracker,
                    checks,
                    base_syncs: Arc::new(Mutex::new(0)),
                    ready: Arc::default(),
                }),
            },
            sink: sink.clone(),
        },
    );
    let dashboard = orchestrator.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));

    // Failure #1: transient agent failure.
    let first = wait_for_launch(&mut launches).await;
    first
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;

    // Attempt #2 publishes PR -> Waiting (ignored) -> Unavailable (ignored) -> Failed (#2).
    let second = wait_for_launch(&mut launches).await;
    track_published(second).await;
    step(31_000).await;
    step(31_000).await;
    step(31_000).await;
    step(1_200).await;

    // Attempt #3 publishes PR -> Failed (#3 == limit) -> permanent max_failures_reached.
    let third = wait_for_launch(&mut launches).await;
    track_published(third).await;
    step(31_000).await;

    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["counts"]["running"], 0);
    assert_eq!(state["counts"]["retrying"], 0);
    assert_eq!(state["issues"][0]["last_result"]["event"], "failed");
    assert_eq!(
        state["issues"][0]["last_result"]["reason"],
        "max_failures_reached"
    );
    assert_eq!(state["issues"][0]["review"]["awaiting_review"], false);
    assert_eq!(state["issues"][0]["review"]["ci"]["run_url"], run_url_2);

    let reports = sink.reports.lock().unwrap().clone();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].0, "GH-1");
    assert_eq!(reports[0].1.agent_kind, None);
    assert_eq!(reports[0].1.reason, "max_failures_reached");
    assert_eq!(reports[0].1.excerpt.as_deref(), Some(run_url_2));

    step(40_000).await;
    assert!(launches.try_recv().is_err());
    let _ = shutdown.send(true);
    task.await.unwrap();
    drop(temp);
}

#[tokio::test(start_paused = true)]
async fn quota_waits_and_slot_exhaustion_do_not_increment_failure_count() {
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.max_concurrent_agents = 1;
    workflow.settings.agent.kind = AgentKind::Codex;
    workflow.settings.agent.fallback = vec![AgentKind::Antigravity];
    workflow.settings.agent.max_consecutive_failures = Some(2);
    workflow.settings.agent.max_retry_backoff_ms = 1_000;
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let (tx, mut launches) = mpsc::unbounded_channel();
    let mut orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker.clone(),
        FakeAgent {
            launches: tx,
            announce_session: false,
            review: None,
        },
    );
    let dashboard = orchestrator.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));

    // Failure #1 on GH-1 (count = 1 < 2).
    let first = wait_for_launch(&mut launches).await;
    assert_eq!(first.run.ticket.identifier, "GH-1");
    first
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(100).await;

    // Occupy the only slot with GH-2 so GH-1 hits slot_unavailable when its retry fires.
    tracker.0.lock().unwrap().tickets.push(ticket("GH-2", 2));
    step(150).await;
    let blocker = wait_for_launch(&mut launches).await;
    assert_eq!(blocker.run.ticket.identifier, "GH-2");
    step(1_100).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["reason"], "slot_unavailable");
    blocker.finish.send(Outcome::Permanent("done")).unwrap();
    step(1_200).await;

    // GH-1 resumes on Codex -> QuotaExhausted -> switches to Antigravity (count still 1).
    let codex_quota = wait_for_launch(&mut launches).await;
    assert_eq!(codex_quota.run.ticket.identifier, "GH-1");
    assert_eq!(codex_quota.run.agent_kind, AgentKind::Codex);
    codex_quota
        .finish
        .send(Outcome::QuotaExhausted(None))
        .unwrap();
    step(100).await;

    // Antigravity also hits QuotaExhausted -> agent_quota_wait (count still 1).
    let agy_quota = wait_for_launch(&mut launches).await;
    assert_eq!(agy_quota.run.ticket.identifier, "GH-1");
    assert_eq!(agy_quota.run.agent_kind, AgentKind::Antigravity);
    agy_quota
        .finish
        .send(Outcome::QuotaExhausted(None))
        .unwrap();
    step(100).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["reason"], "agent_quota_wait");

    // Advance past quota cooldown: GH-1 launches again (not blocked!) and only stops on failure #2.
    step(1_200).await;
    let resumed = wait_for_launch(&mut launches).await;
    assert_eq!(resumed.run.ticket.identifier, "GH-1");
    resumed
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(200).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["counts"]["retrying"], 0);
    assert_eq!(state["issues"][0]["last_result"]["event"], "failed");
    assert_eq!(
        state["issues"][0]["last_result"]["reason"],
        "max_failures_reached"
    );

    step(5_000).await;
    assert!(launches.try_recv().is_err());
    let _ = shutdown.send(true);
    task.await.unwrap();
    drop(temp);
}

#[tokio::test(start_paused = true)]
async fn consecutive_failures_reset_after_review_ready_and_local_handoff_relaunch() {
    // Part A: review_ready + new human revision resets the counter.
    let (temp, workspaces, mut workflow) = workspace_fixture(100, 1);
    workflow.settings.agent.max_consecutive_failures = Some(2);
    workflow.settings.agent.max_retry_backoff_ms = 1_000;
    workflow.settings.github_publish = Some(meloetta::workflow::GitHubPublishSettings {
        head_repository: None,
        branches: None,
        repository: None,
        base: "main".into(),
        review: Some(meloetta::workflow::GitHubReviewSettings {
            automatic: None,
            label: Some("meloetta".into()),
            status: None,
            workflow: "nix.yml".into(),
        }),
        blocked: None,
    });
    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let checks = Arc::new(Mutex::new(VecDeque::from([ReviewCheck {
        outcome: ReviewOutcome::Ready,
        ci: None,
    }])));
    let (tx, mut launches) = mpsc::unbounded_channel();
    let orchestrator = Orchestrator::new(
        workflow,
        workspaces,
        tracker.clone(),
        FakeAgent {
            launches: tx,
            announce_session: false,
            review: Some(FakeReview {
                tracker: tracker.clone(),
                checks,
                base_syncs: Arc::new(Mutex::new(0)),
                ready: Arc::default(),
            }),
        },
    );
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));

    // Failure #1, then PR reaches review_ready (FakeReview clears routing label).
    let first = wait_for_launch(&mut launches).await;
    first
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;
    let second = wait_for_launch(&mut launches).await;
    track_published(second).await;
    step(31_000).await;

    // Human requests a new revision by re-adding the routing label.
    tracker.0.lock().unwrap().tickets[0]
        .labels
        .push("meloetta".into());
    step(200).await;
    // Counter was reset to 0: a transient failure must retry instead of hitting limit=2.
    let rev_one = wait_for_launch(&mut launches).await;
    rev_one
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;
    let rev_two = wait_for_launch(&mut launches).await;
    tracker.0.lock().unwrap().tickets[0].labels.clear();
    rev_two.finish.send(Outcome::ReviewReady).unwrap();
    step(200).await;
    let _ = shutdown.send(true);
    task.await.unwrap();
    drop(temp);

    // Part B: local_handoff + manual marker removal resets the counter.
    let (temp_local, workspaces_local, mut workflow_local) = workspace_fixture(100, 1);
    workflow_local.settings.agent.max_consecutive_failures = Some(2);
    workflow_local.settings.agent.max_retry_backoff_ms = 1_000;
    let tracker_local = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-2", 1)],
        ..State::default()
    })));
    let mut harness = Fixture::with_tracker(
        temp_local,
        workspaces_local.clone(),
        workflow_local,
        tracker_local,
        false,
    );
    let first = harness.launch().await;
    first
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;
    let handed_off = harness.launch().await;
    let marker = workspaces_local
        .path(&handed_off.run.ticket)
        .join(".git/meloetta-local-handoff");
    handed_off.finish.send(Outcome::LocalHandoff).unwrap();
    step(200).await;
    assert!(marker.exists());

    // Operator removes local handoff marker to trigger a manual relaunch.
    std::fs::remove_file(&marker).unwrap();
    step(200).await;
    let relaunched_one = harness.launch().await;
    relaunched_one
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;
    // Counter was reset: second attempt launches instead of blocking after 1 failure.
    let relaunched_two = harness.launch().await;
    relaunched_two.finish.send(Outcome::LocalHandoff).unwrap();
    step(200).await;
    harness.stop().await;
}

#[tokio::test(start_paused = true)]
async fn max_consecutive_failures_hot_reload_and_recovery_persistence() {
    // Part A: hot reload rejects invalid 0 and wakes/blocks pending retry when limit is lowered.
    let (temp, _, _) = workspace_fixture(100, 1);
    let root = temp.path().join("workspaces");
    let source = temp.path().join("source");
    let workflow_path = temp.path().join("WORKFLOW.md");
    let base_workflow = format!(
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [meloetta]\ngithub_publish:\n  base: main\n  blocked:\n    label: meloetta-blocked\n    comment: true\npolling:\n  interval_ms: 100\nworkspace:\n  root: {}\n  source: {}\nagent:\n  max_concurrent_agents: 1\n  max_retry_backoff_ms: 60000\n  max_consecutive_failures: 5\n---\n",
        root.display(),
        source.display(),
    );
    std::fs::write(&workflow_path, &base_workflow).unwrap();

    let tracker = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let sink = BlockedSink::default();
    let (tx, mut launches) = mpsc::unbounded_channel();
    let tracker_cfg = tracker.clone();
    let sink_cfg = sink.clone();
    let mut orchestrator = Orchestrator::from_workflow(workflow_path.clone(), move |workflow| {
        let workspaces = Workspaces::new(
            &workflow.settings.workspace.root,
            &workflow.settings.workspace.source,
        )
        .map_err(|error| error.to_string())?;
        Ok((
            workspaces,
            tracker_cfg.clone(),
            BlockedRecordingAgent {
                inner: FakeAgent {
                    launches: tx.clone(),
                    announce_session: false,
                    review: None,
                },
                sink: sink_cfg.clone(),
            },
        ))
    })
    .unwrap();
    let dashboard = orchestrator.enable_dashboard().router();
    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(orchestrator.run(receiver));

    // Accumulate 2 consecutive failures (now waiting 20s backoff).
    let first = wait_for_launch(&mut launches).await;
    first
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(10_200).await;
    let second = wait_for_launch(&mut launches).await;
    second
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(100).await;

    // Invalid reload (0) is ignored and keeps the pending retry intact.
    std::fs::write(
        &workflow_path,
        base_workflow.replace("max_consecutive_failures: 5", "max_consecutive_failures: 0"),
    )
    .unwrap();
    step(200).await;
    assert!(sink.reports.lock().unwrap().is_empty());

    // Valid reload lowering limit to 2 wakes the pending retry and blocks without a 3rd launch.
    std::fs::write(
        &workflow_path,
        base_workflow.replace("max_consecutive_failures: 5", "max_consecutive_failures: 2"),
    )
    .unwrap();
    step(300).await;
    assert!(launches.try_recv().is_err());
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["counts"]["retrying"], 0);
    assert_eq!(state["issues"][0]["last_result"]["event"], "failed");
    assert_eq!(
        state["issues"][0]["last_result"]["reason"],
        "max_failures_reached"
    );
    let reports = sink.reports.lock().unwrap().clone();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].1.reason, "max_failures_reached");
    let _ = shutdown.send(true);
    task.await.unwrap();
    drop(temp);

    // Part B: hot reload lowering limit preserves an active ci_waiting check so CI can still pass.
    let (temp_ci, _, _) = workspace_fixture(100, 1);
    let root_ci = temp_ci.path().join("workspaces");
    let source_ci = temp_ci.path().join("source");
    let workflow_path_ci = temp_ci.path().join("WORKFLOW.md");
    let ci_workflow = format!(
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [meloetta]\ngithub_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\npolling:\n  interval_ms: 100\nworkspace:\n  root: {}\n  source: {}\nagent:\n  max_concurrent_agents: 1\n  max_retry_backoff_ms: 1000\n  max_consecutive_failures: 2\n---\n",
        root_ci.display(),
        source_ci.display(),
    );
    std::fs::write(&workflow_path_ci, &ci_workflow).unwrap();
    let tracker_ci = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let checks_ci = Arc::new(Mutex::new(VecDeque::from([ReviewCheck {
        outcome: ReviewOutcome::Ready,
        ci: None,
    }])));
    let (tx_ci, mut launches_ci) = mpsc::unbounded_channel();
    let tracker_ci_cfg = tracker_ci.clone();
    let checks_ci_cfg = checks_ci.clone();
    let mut orchestrator_ci =
        Orchestrator::from_workflow(workflow_path_ci.clone(), move |workflow| {
            let workspaces = Workspaces::new(
                &workflow.settings.workspace.root,
                &workflow.settings.workspace.source,
            )
            .map_err(|error| error.to_string())?;
            Ok((
                workspaces,
                tracker_ci_cfg.clone(),
                FakeAgent {
                    launches: tx_ci.clone(),
                    announce_session: false,
                    review: Some(FakeReview {
                        tracker: tracker_ci_cfg.clone(),
                        checks: checks_ci_cfg.clone(),
                        base_syncs: Arc::new(Mutex::new(0)),
                        ready: Arc::default(),
                    }),
                },
            ))
        })
        .unwrap();
    let dashboard_ci = orchestrator_ci.enable_dashboard().router();
    let (shutdown_ci, receiver_ci) = watch::channel(false);
    let task_ci = tokio::spawn(orchestrator_ci.run(receiver_ci));

    let first_ci = wait_for_launch(&mut launches_ci).await;
    first_ci
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;
    let second_ci = wait_for_launch(&mut launches_ci).await;
    track_published(second_ci).await;
    step(100).await;
    // Lower limit to 1 while ci_waiting is active: CI still runs and hands off cleanly.
    std::fs::write(
        &workflow_path_ci,
        ci_workflow.replace("max_consecutive_failures: 2", "max_consecutive_failures: 1"),
    )
    .unwrap();
    step(31_000).await;
    let state_ci = dashboard_json(&dashboard_ci, "/api/v1/state").await;
    assert_eq!(
        state_ci["issues"][0]["last_result"]["event"],
        "review_ready"
    );
    let _ = shutdown_ci.send(true);
    task_ci.await.unwrap();
    drop(temp_ci);

    // Part C: recovery persists consecutive_failures across restarts and defaults missing field to 0.
    let (temp_rec, workspaces_rec, mut workflow_rec) = workspace_fixture(100, 1);
    workflow_rec.settings.agent.max_consecutive_failures = Some(3);
    workflow_rec.settings.agent.max_retry_backoff_ms = 1_000;
    let tracker_rec = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let mut harness =
        Fixture::with_tracker(temp_rec, workspaces_rec, workflow_rec, tracker_rec, false);
    for _ in 0..2 {
        let launch = harness.launch().await;
        launch
            .finish
            .send(Outcome::Transient("agent_turn_timeout"))
            .unwrap();
        step(0).await;
        let saved: Value =
            serde_json::from_str(&std::fs::read_to_string(harness.recovery_file()).unwrap())
                .unwrap();
        if saved["retries"][0]["consecutive_failures"] == 2 {
            break;
        }
        step(1_200).await;
    }
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(harness.recovery_file()).unwrap()).unwrap();
    assert_eq!(saved["retries"][0]["consecutive_failures"], 2);

    // Reboot with max_consecutive_failures = 3: one more failure triggers max_failures_reached.
    let (mut harness, dashboard_rec) = harness
        .reboot(
            |workflow| {
                workflow.settings.agent.max_consecutive_failures = Some(3);
                workflow.settings.agent.max_retry_backoff_ms = 1_000;
            },
            None,
        )
        .await;
    step(0).await;
    step(1_200).await;
    let third = harness.launch().await;
    third
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(200).await;
    let state_rec = dashboard_json(&dashboard_rec, "/api/v1/state").await;
    assert_eq!(
        state_rec["issues"][0]["last_result"]["reason"],
        "max_failures_reached"
    );
    step(5_000).await;
    assert!(harness.launches.try_recv().is_err());
    harness.stop().await;

    // Legacy recovery snapshot without consecutive_failures restores cleanly as 0.
    let (temp_legacy, workspaces_legacy, mut workflow_legacy) = workspace_fixture(100, 1);
    workflow_legacy.settings.agent.max_consecutive_failures = Some(2);
    workflow_legacy.settings.agent.max_retry_backoff_ms = 1_000;
    let tracker_legacy = FakeTracker(Arc::new(Mutex::new(State {
        tickets: vec![ticket("GH-1", 1)],
        ..State::default()
    })));
    let mut harness_legacy = Fixture::with_tracker(
        temp_legacy,
        workspaces_legacy,
        workflow_legacy,
        tracker_legacy,
        false,
    );
    let first_legacy = harness_legacy.launch().await;
    first_legacy
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    let path = harness_legacy.recovery_file();
    let mut saved_legacy: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    saved_legacy["retries"][0]
        .as_object_mut()
        .unwrap()
        .remove("consecutive_failures");
    std::fs::write(&path, serde_json::to_string(&saved_legacy).unwrap()).unwrap();
    let (mut harness_legacy, _) = harness_legacy
        .reboot(
            |workflow| {
                workflow.settings.agent.max_consecutive_failures = Some(2);
                workflow.settings.agent.max_retry_backoff_ms = 1_000;
            },
            None,
        )
        .await;
    step(0).await;
    step(1_200).await;
    // Restored with consecutive_failures = 0, so 1st failure after reboot still retries!
    let after_reboot = harness_legacy.launch().await;
    after_reboot
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(1_200).await;
    let second_after_reboot = harness_legacy.launch().await;
    second_after_reboot
        .finish
        .send(Outcome::Permanent("done"))
        .unwrap();
    harness_legacy.stop().await;
}

#[tokio::test(start_paused = true)]
async fn operator_retry_unblocks_max_failures_reached_and_resets_consecutive_failures() {
    let (mut fixture, dashboard) = Fixture::concurrent(
        vec![ticket("GH-1", 1), ticket("GH-2", 2)],
        "  max_concurrent_agents: 2\n  max_consecutive_failures: 2",
    );
    let (first, second) = launch_two(&mut fixture, "GH-1", "GH-2").await;

    // GH-1 hits max_consecutive_failures (2) and enters blocked state.
    first
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    // GH-2 has 1 transient failure and sits in pending retry.
    second
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(10).await;

    // Manual operator retry on pending GH-2 resets consecutive_failures to 0 and launches immediately.
    let detail_2 = dashboard_json(&dashboard, "/api/v1/GH-2").await;
    assert_eq!(detail_2["retryable"], true);
    let (status, accepted_2) = post_retry(&dashboard, "/api/v1/GH-2/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    assert_eq!(accepted_2["previous_state"], "retrying");

    let gh2_relaunch = fixture.launch().await;
    assert_eq!(gh2_relaunch.run.ticket.identifier, "GH-2");
    // Failing once more must NOT hit max_failures_reached because manual retry reset the counter.
    gh2_relaunch
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(20_500).await;

    // Both GH-1 (2nd failure attempt) and GH-2 (still retrying after reset) launch.
    let (gh1_second, gh2_after_reset) = launch_two(&mut fixture, "GH-1", "GH-2").await;
    gh2_after_reset
        .finish
        .send(Outcome::Permanent("done"))
        .unwrap();
    gh1_second
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(10).await;

    // GH-1 is now permanently blocked with max_failures_reached and retryable in dashboard.
    let detail_1 = dashboard_json(&dashboard, "/api/v1/GH-1").await;
    assert_eq!(detail_1["last_result"]["event"], "failed");
    assert_eq!(detail_1["last_result"]["reason"], "max_failures_reached");
    assert_eq!(detail_1["retryable"], true);

    // Operator retries blocked GH-1 from dashboard -> unblocked with counter reset to 0.
    let (status, accepted_1) = post_retry(&dashboard, "/api/v1/GH-1/retry", "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    assert_eq!(accepted_1["previous_state"], "blocked");

    let gh1_third = fixture.launch().await;
    assert_eq!(gh1_third.run.ticket.identifier, "GH-1");
    // 1st failure after operator unblock must schedule a retry (budget restored to 2).
    gh1_third
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(40_500).await;

    let gh1_fourth = fixture.launch().await;
    assert_eq!(gh1_fourth.run.ticket.identifier, "GH-1");
    // 2nd consecutive failure hits max_failures_reached again.
    gh1_fourth
        .finish
        .send(Outcome::Transient("agent_turn_timeout"))
        .unwrap();
    step(0).await;
    step(60_500).await;
    assert!(fixture.launches.try_recv().is_err());

    let detail_1_again = dashboard_json(&dashboard, "/api/v1/GH-1").await;
    assert_eq!(detail_1_again["last_result"]["event"], "failed");
    assert_eq!(
        detail_1_again["last_result"]["reason"],
        "max_failures_reached"
    );
    fixture.stop().await;
}

async fn post_refresh(router: &Router, body: &str) -> (axum::http::StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/refresh")
                .header(axum::http::header::HOST, "127.0.0.1:8080")
                .header(axum::http::header::ORIGIN, "http://127.0.0.1:8080")
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test(start_paused = true)]
async fn refresh_endpoint_triggers_immediate_reconcile_and_poll_with_coalescing() {
    let (temp, workspaces, workflow) = workspace_fixture(60_000, 1);
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("GH-1", 1)];
    let (launches, pending) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches,
            announce_session: true,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker.clone(), pending, runner);

    // Initial tick at t=0 launches GH-1
    let first = fixture.launch().await;
    assert_eq!(first.run.ticket.identifier, "GH-1");
    step(10).await;
    let reads_before = tracker.0.lock().unwrap().reads;
    let refreshes_before = tracker.0.lock().unwrap().refreshes;

    // Make GH-1 ineligible and add a new eligible ticket GH-2 while poll_interval is 60s
    {
        let mut state = tracker.0.lock().unwrap();
        state.tickets[0].labels.clear();
        state.tickets.push(ticket("GH-2", 2));
    }

    // Burst of concurrent POST /api/v1/refresh requests before the orchestrator runs the cycle
    let (status_a, body_a) = post_refresh(&router, "").await;
    let (status_b, body_b) = post_refresh(&router, "{}").await;
    assert_eq!(status_a, axum::http::StatusCode::ACCEPTED);
    assert_eq!(body_a["queued"], true);
    assert_eq!(body_a["coalesced"], false);
    assert_eq!(body_a["operations"], json!(["poll", "reconcile"]));
    assert!(meloetta::tracker::parse_date(body_a["requested_at"].as_str().unwrap()).is_some());

    assert_eq!(status_b, axum::http::StatusCode::ACCEPTED);
    assert_eq!(body_b["queued"], true);
    assert_eq!(body_b["coalesced"], true);
    assert_eq!(body_b["operations"], json!(["poll", "reconcile"]));

    // Without advancing time anywhere near 60s, reconcile stops GH-1 immediately
    step(10).await;
    assert!(*first.stop.borrow());
    assert_eq!(tracker.0.lock().unwrap().refreshes, refreshes_before + 1);
    // Slot was full during that first refresh (GH-1 hadn't finished yet), so finish GH-1
    first.finish.send(Outcome::Cancelled).unwrap();
    step(10).await;

    // Trigger a fresh refresh after previous cycle completed -> coalesced: false, polls & launches GH-2 immediately
    let (status_c, body_c) = post_refresh(&router, "{}").await;
    assert_eq!(status_c, axum::http::StatusCode::ACCEPTED);
    assert_eq!(body_c["coalesced"], false);

    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.identifier, "GH-2");
    assert_eq!(tracker.0.lock().unwrap().reads, reads_before + 1);

    second.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn dashboard_exposes_rate_limits_session_id_and_tracker_state() {
    let (temp, workspaces, workflow) = workspace_fixture(60_000, 1);
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("GH-81", 1)];
    let (launches, pending) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches,
            announce_session: false,
            review: None,
        },
    );
    let router = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker.clone(), pending, runner);

    let launch = fixture.launch().await;
    step(10).await;

    // Before SessionEvent::Started and before any rate_limits update
    let before = dashboard_json(&router, "/api/v1/state").await;
    assert!(before["rate_limits"].is_null());
    assert_eq!(before["running"][0]["issue_identifier"], "GH-81");
    assert_eq!(before["running"][0]["state"], "open");
    assert!(before["running"][0]["session_id"].is_null());

    let detail_before = dashboard_json(&router, "/api/v1/GH-81").await;
    assert_eq!(detail_before["running"]["state"], "open");
    assert!(detail_before["running"]["session_id"].is_null());

    // Announce session_id and emit rate_limits with sensitive header that must be scrubbed
    launch
        .events
        .send(SessionEvent::Started {
            key: launch.run.key,
            session_id: "thread-81-turn-1".into(),
        })
        .unwrap();
    launch
        .events
        .send(SessionEvent::Metrics {
            key: launch.run.key,
            usage: TokenUsage {
                input_tokens: Some(10),
                output_tokens: Some(5),
                total_tokens: Some(15),
            },
            rate_limits: json!({
                "primary": { "usedPercent": 15, "resetsAt": 1700000100 },
                "authorization": "Bearer top-secret",
                "headers": { "x-api-key": "sk-secret123456" }
            })
            .as_object()
            .cloned(),
        })
        .unwrap();
    step(10).await;

    let mid = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(mid["rate_limits"]["primary"]["usedPercent"], 15);
    assert_eq!(mid["rate_limits"]["primary"]["resetsAt"], 1700000100);
    assert!(mid["rate_limits"].get("authorization").is_none());
    assert!(mid["rate_limits"].get("headers").is_none());
    assert!(!mid.to_string().contains("top-secret"));
    assert!(!mid.to_string().contains("sk-secret123456"));
    assert_eq!(mid["running"][0]["session_id"], "thread-81-turn-1");
    assert_eq!(mid["running"][0]["state"], "open");

    let detail_mid = dashboard_json(&router, "/api/v1/GH-81").await;
    assert_eq!(detail_mid["running"]["session_id"], "thread-81-turn-1");
    assert_eq!(detail_mid["running"]["state"], "open");

    // Metrics event with rate_limits: None preserves last observed rate_limits
    launch
        .events
        .send(SessionEvent::Metrics {
            key: launch.run.key,
            usage: TokenUsage {
                input_tokens: Some(20),
                output_tokens: Some(10),
                total_tokens: Some(30),
            },
            rate_limits: None,
        })
        .unwrap();
    step(10).await;
    let preserved = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(preserved["rate_limits"]["primary"]["usedPercent"], 15);

    // Update tracker state (trimmed, case-preserving) and trigger POST /api/v1/refresh -> state updates on running row
    tracker.0.lock().unwrap().tickets[0].state = " Open ".into();
    let (status, _) = post_refresh(&router, "").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    step(10).await;

    let refreshed_state = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(refreshed_state["running"][0]["state"], "Open");
    assert_eq!(
        refreshed_state["running"][0]["session_id"],
        "thread-81-turn-1"
    );
    let refreshed_detail = dashboard_json(&router, "/api/v1/GH-81").await;
    assert_eq!(refreshed_detail["running"]["state"], "Open");
    assert_eq!(
        refreshed_detail["running"]["session_id"],
        "thread-81-turn-1"
    );

    // Newer rate_limits replaces previous snapshot
    launch
        .events
        .send(SessionEvent::Metrics {
            key: launch.run.key,
            usage: TokenUsage::default(),
            rate_limits: json!({ "primary": { "usedPercent": 42 } })
                .as_object()
                .cloned(),
        })
        .unwrap();
    step(10).await;
    let updated = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(
        updated["rate_limits"],
        json!({ "primary": { "usedPercent": 42 } })
    );

    // Terminal state transition during refresh updates state on the stopping running row
    tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    let (status, _) = post_refresh(&router, "{}").await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED);
    step(10).await;
    let stopping_state = dashboard_json(&router, "/api/v1/state").await;
    assert_eq!(stopping_state["running"][0]["state"], "closed");
    assert_eq!(stopping_state["running"][0]["phase"], "stopping");
    assert!(*launch.stop.borrow());

    launch.finish.send(Outcome::Cancelled).unwrap();
    fixture.stop().await;
}

// The first run deliberately has no dashboard subscriber.
#[tokio::test(start_paused = true)]
async fn observability_restores_headless_results_and_accumulates_across_agents() {
    let mut issue = ticket("first-result", 1);
    issue.title = "Titre du ticket GITHUB_TOKEN=fixture-title-secret".into();
    issue.url = Some("https://example.test/issues/1?access_token=fixture-issue-secret".into());
    let mut fixture = Fixture::new(vec![issue]);
    let first = fixture.launch().await;
    first
        .events
        .send(SessionEvent::Metrics {
            key: first.run.key,
            usage: TokenUsage {
                input_tokens: Some(11),
                output_tokens: Some(4),
                total_tokens: Some(15),
            },
            rate_limits: Some(
                json!({"raw":"fixture-rate-limit-secret"})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        })
        .unwrap();
    first
        .events
        .send(SessionEvent::ReviewObserved {
            key: first.run.key,
            observation: ReviewObservation {
                pull_url: "https://example.test/pull/42?token=fixture-pull-secret".into(),
                commit: "a".repeat(40),
                awaiting_review: true,
                ci: Some(CiObservation {
                    status: CiStatus::Failed,
                    observed_at: time::OffsetDateTime::now_utc(),
                    run_url: Some("https://example.test/actions/runs/99#fixture-ci-secret".into()),
                }),
            },
        })
        .unwrap();
    step(250).await;
    first
        .finish
        .send(Outcome::Permanent("fixture-result-secret"))
        .unwrap();
    step(0).await;
    fixture.tracker.0.lock().unwrap().tickets.clear();
    fixture.task.abort();

    let (mut fixture, dashboard) = fixture
        .reboot(
            |workflow| workflow.settings.agent.kind = AgentKind::Grok,
            None,
        )
        .await;
    step(0).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["metrics_by_agent"]["codex"], state["agent_totals"]);
    assert_eq!(state["agent_totals"]["input_tokens"], 11);
    assert_eq!(state["agent_totals"]["output_tokens"], 4);
    assert_eq!(state["agent_totals"]["total_tokens"], 15);
    assert!(state["agent_totals"]["seconds_running"].as_f64().unwrap() >= 0.25);
    assert_eq!(state["rate_limits"], Value::Null);
    let restored = &state["issues"][0];
    assert_eq!(restored["issue_id"], "first-result");
    assert_eq!(restored["issue_identifier"], "first-result");
    assert_eq!(
        restored["issue_title"],
        "Titre du ticket GITHUB_TOKEN=[REDACTED]"
    );
    assert_eq!(restored["issue_url"], "https://example.test/issues/1");
    assert_eq!(restored["last_event"]["event"], "failed");
    assert_eq!(restored["last_result"]["event"], "failed");
    assert_eq!(restored["last_result"]["reason"], Value::Null);
    assert_eq!(
        restored["review"]["pull_url"],
        "https://example.test/pull/42"
    );
    assert_eq!(restored["review"]["ci"]["status"], "failed");
    assert_eq!(
        restored["review"]["ci"]["run_url"],
        "https://example.test/actions/runs/99"
    );
    assert_eq!(
        dashboard_json(&dashboard, "/api/v1/first-result").await["last_result"],
        restored["last_result"],
    );
    let snapshot = std::fs::read_to_string(observability_file(&fixture)).unwrap();
    assert!(!snapshot.contains("-secret"), "{snapshot}");

    fixture.tracker.0.lock().unwrap().tickets = vec![ticket("second-result", 1)];
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.agent_kind, AgentKind::Grok);
    second
        .events
        .send(SessionEvent::Metrics {
            key: second.run.key,
            usage: TokenUsage {
                input_tokens: Some(7),
                output_tokens: Some(2),
                total_tokens: Some(9),
            },
            rate_limits: None,
        })
        .unwrap();
    step(300).await;
    second.finish.send(Outcome::Completed).unwrap();
    step(0).await;
    fixture.tracker.0.lock().unwrap().tickets.clear();
    let before = dashboard_json(&dashboard, "/api/v1/state").await;
    let (fixture, dashboard) = fixture.reboot(|_| {}, None).await;
    step(0).await;
    let after = dashboard_json(&dashboard, "/api/v1/state").await;
    for field in ["agent_totals", "metrics_by_agent"] {
        assert_eq!(before[field], after[field]);
    }
    assert_eq!(after["agent_totals"]["input_tokens"], 18);
    assert_eq!(after["agent_totals"]["output_tokens"], 6);
    assert_eq!(after["agent_totals"]["total_tokens"], 24);
    assert!(after["agent_totals"]["seconds_running"].as_f64().unwrap() >= 0.55);
    assert_eq!(after["issues"].as_array().unwrap().len(), 2);
    fixture.stop().await;
}

fn observability_file(fixture: &Fixture) -> PathBuf {
    std::fs::read_dir(fixture.recovery_file().parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".meloetta-observability-")
        })
        .expect("observability snapshot")
}

#[tokio::test(start_paused = true)]
async fn observability_failures_do_not_prevent_restoring_retry_and_quota() {
    let capture = capture_logs();
    let mut fixture = Fixture::new(vec![ticket("retry-observability", 1)]);
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Transient("fixture_retry"))
        .unwrap();
    step(0).await;
    edit_recovery(&fixture, |state| {
        state["quotas"] = json!([{
            "agent": "codex",
            "due_at": (time::OffsetDateTime::now_utc() + time::Duration::minutes(1))
                .format(&time::format_description::well_known::Rfc3339).unwrap(),
        }]);
    });
    let path = observability_file(&fixture);
    let valid: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    std::fs::remove_file(&path).unwrap();
    for reason in [
        "missing",
        "unreadable",
        "invalid_json",
        "unsupported_version",
        "scope_mismatch",
    ] {
        match reason {
            "missing" => {}
            "unreadable" => std::os::unix::fs::symlink(fixture.recovery_file(), &path).unwrap(),
            "invalid_json" => std::fs::write(&path, b"{").unwrap(),
            _ => {
                let mut invalid = valid.clone();
                if reason == "unsupported_version" {
                    invalid["version"] = json!(999);
                } else {
                    invalid["scope"] = json!("another-scope");
                }
                std::fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
            }
        }
        let (restarted, dashboard) = fixture.reboot(|_| {}, None).await;
        step(0).await;
        let state = dashboard_json(&dashboard, "/api/v1/state").await;
        assert_eq!(
            state["retrying"][0]["issue_id"], "retry-observability",
            "{reason}"
        );
        assert_eq!(state["retrying"][0]["reason"], "fixture_retry", "{reason}");
        assert_eq!(state["agent_totals"]["total_tokens"], 0, "{reason}");
        assert_eq!(state["issues"][0]["last_result"], Value::Null, "{reason}");
        let recovery: Value =
            serde_json::from_slice(&std::fs::read(restarted.recovery_file()).unwrap()).unwrap();
        assert_eq!(recovery["quotas"][0]["agent"], "codex", "{reason}");
        let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        assert!(
            logs.lines().any(|line| {
                line.contains("observability_read_failed")
                    && line.contains(path.to_str().unwrap())
                    && line.contains(reason)
                    && line.contains("WARN")
            }),
            "{reason}"
        );
        if reason != "missing" {
            std::fs::remove_file(&path).unwrap();
        }
        fixture = restarted;
    }
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn observability_reload_isolates_repositories_with_the_same_workflow_and_root() {
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let config = std::fs::read_to_string(&path).unwrap();
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first-project", 1), ticket("old-run", 2)];
    let original = tracker.clone();
    let (sender, launches) = mpsc::unbounded_channel();
    let mut runner = Orchestrator::from_workflow(path, move |workflow| {
        let settings = &workflow.settings;
        let workspaces = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
            .map_err(|error| error.to_string())?;
        let tracker = if settings.tracker.issue_repository() == "test/project" {
            original.clone()
        } else {
            FakeTracker::default()
        };
        Ok((
            workspaces,
            tracker,
            FakeAgent {
                launches: sender.clone(),
                announce_session: false,
                review: None,
            },
        ))
    })
    .unwrap();
    let dashboard = runner.enable_dashboard().router();
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);
    let first = fixture.launch().await;
    first
        .events
        .send(SessionEvent::Metrics {
            key: first.run.key,
            usage: TokenUsage {
                total_tokens: Some(23),
                ..TokenUsage::default()
            },
            rate_limits: None,
        })
        .unwrap();
    first.finish.send(Outcome::Permanent("done")).unwrap();
    step(100).await;
    let old_run = fixture.launch().await;
    assert_eq!(old_run.run.ticket.id, "old-run");

    fixture.replace_workflow(&config.replace("test/project", "test/other"));
    step(100).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["issues"], json!([]));
    assert_eq!(state["agent_totals"]["total_tokens"], 0);

    old_run
        .events
        .send(SessionEvent::Metrics {
            key: old_run.run.key,
            usage: TokenUsage {
                total_tokens: Some(42),
                ..TokenUsage::default()
            },
            rate_limits: None,
        })
        .unwrap();
    old_run
        .finish
        .send(Outcome::Permanent("old_run_finished"))
        .unwrap();
    step(0).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["issues"], json!([]));
    assert_eq!(state["agent_totals"]["total_tokens"], 0);
    assert_eq!(state["agent_totals"]["seconds_running"], 0.0);

    fixture.tracker.0.lock().unwrap().tickets.clear();
    fixture.replace_workflow(&config);
    step(100).await;
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["issues"][0]["issue_id"], "first-project");
    assert_eq!(state["agent_totals"]["total_tokens"], 23);
    fixture.stop().await;
}

#[derive(Clone)]
struct RecordingNotifier {
    events: Arc<Mutex<Vec<NotificationEvent>>>,
    subscribed: Vec<NotificationKind>,
    timeout: Duration,
    gate: Option<Arc<tokio::sync::Notify>>,
    failure: Option<String>,
    sleep_for: Option<Duration>,
}

impl RecordingNotifier {
    fn new(subscribed: Vec<NotificationKind>) -> Self {
        Self {
            events: Arc::new(Mutex::new(Vec::new())),
            subscribed,
            timeout: Duration::from_secs(5),
            gate: None,
            failure: None,
            sleep_for: None,
        }
    }

    fn snapshot(&self) -> Vec<NotificationEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl Notifier for RecordingNotifier {
    fn subscribes(&self, kind: NotificationKind) -> bool {
        self.subscribed.contains(&kind)
    }

    fn timeout(&self) -> Duration {
        self.timeout
    }

    fn notify(
        &self,
        event: NotificationEvent,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
        Box::pin(async move {
            self.events.lock().unwrap().push(event);
            if let Some(gate) = &self.gate {
                gate.notified().await;
            }
            if let Some(delay) = self.sleep_for {
                tokio::time::sleep(delay).await;
            }
            if let Some(error) = &self.failure {
                return Err(error.clone());
            }
            Ok(())
        })
    }
}

struct SecretFakeAgent {
    inner: FakeAgent,
    secrets: SecretRedactor,
}

impl Agent for SecretFakeAgent {
    fn diagnostic_secrets(&self) -> SecretRedactor {
        self.secrets.clone()
    }

    fn supports_publication(&self, kind: AgentKind) -> bool {
        self.inner.supports_publication(kind)
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        self.inner.run(run, stop, events)
    }
}

#[tokio::test(start_paused = true)]
async fn notifications_emit_pr_published_and_review_ready_with_dedup_and_new_sha() {
    let notifier = Arc::new(RecordingNotifier::new(vec![
        NotificationKind::PrPublished,
        NotificationKind::ReviewReady,
    ]));

    // 1. Direct Outcome::HandedOff (publication without review)
    {
        let (temp, workspaces, workflow) = workspace_fixture(100, 1);
        let tracker = FakeTracker::default();
        let mut issue = ticket("GH-50-direct", 1);
        issue.url = Some("https://github.com/test/project/issues/50".into());
        tracker.0.lock().unwrap().tickets = vec![issue];
        let (launch, launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session: false,
                review: None,
            },
        )
        .with_notifier(notifier.clone());
        let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);
        let attempt = fixture.launch().await;
        attempt
            .events
            .send(SessionEvent::ReviewObserved {
                key: attempt.run.key,
                observation: ReviewObservation {
                    pull_url: "https://github.com/test/project/pull/10".into(),
                    commit: "d".repeat(40),
                    awaiting_review: false,
                    ci: None,
                },
            })
            .unwrap();
        attempt.finish.send(Outcome::HandedOff).unwrap();
        step(50).await;
        fixture.stop().await;

        let sent = notifier.snapshot();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].kind, NotificationKind::PrPublished);
        assert_eq!(sent[0].issue_id.as_deref(), Some("GH-50-direct"));
        assert_eq!(
            sent[0].pull_url.as_deref(),
            Some("https://github.com/test/project/pull/10")
        );
        assert_eq!(sent[0].commit.as_deref(), Some("d".repeat(40).as_str()));
    }

    // 2. Review flow: TrackReview -> follow_review Ready, replay dedup, then new SHA
    let notifier = Arc::new(RecordingNotifier::new(vec![
        NotificationKind::PrPublished,
        NotificationKind::ReviewReady,
    ]));
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let config = std::fs::read_to_string(&path).unwrap().replace(
        "polling:",
        "github_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\npolling:",
    );
    let workflow = Workflow::parse(&config).unwrap();
    let tracker = FakeTracker::default();
    let mut issue = ticket("GH-50-review", 1);
    issue.url = Some("https://github.com/test/project/issues/51".into());
    tracker.0.lock().unwrap().tickets = vec![issue];
    let checks = Arc::new(Mutex::new(VecDeque::from([ReviewCheck {
        ci: Some(CiObservation {
            status: CiStatus::Success,
            observed_at: time::OffsetDateTime::now_utc(),
            run_url: Some("https://github.com/test/project/actions/runs/1".into()),
        }),
        outcome: ReviewOutcome::Ready,
    }])));
    let (launch, launches) = mpsc::unbounded_channel();
    let runner = Orchestrator::new(
        workflow,
        workspaces.clone(),
        tracker.clone(),
        FakeAgent {
            launches: launch,
            announce_session: false,
            review: Some(FakeReview {
                tracker: tracker.clone(),
                checks: checks.clone(),
                base_syncs: Arc::new(Mutex::new(0)),
                ready: Arc::new(Mutex::new(Vec::new())),
            }),
        },
    )
    .with_notifier(notifier.clone());
    let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);

    let sha_a = "a".repeat(40);
    let sha_c = "c".repeat(40);
    let pull_url = "https://github.com/test/project/pull/42".to_owned();

    // Attempt 1: TrackReview twice for same SHA (deduped) + follow_review Ready
    let first = fixture.launch().await;
    for _ in 0..2 {
        first
            .events
            .send(SessionEvent::TrackReview {
                key: first.run.key,
                target: ReviewTarget {
                    number: 42,
                    pull_url: pull_url.clone(),
                    commit: sha_a.clone(),
                },
            })
            .unwrap();
    }
    first
        .finish
        .send(Outcome::Transient("review_handoff_pending"))
        .unwrap();
    step(0).await;
    step(30_000).await;

    let sent = notifier.snapshot();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0].kind, NotificationKind::PrPublished);
    assert_eq!(sent[0].commit.as_deref(), Some(sha_a.as_str()));
    assert_eq!(sent[1].kind, NotificationKind::ReviewReady);
    assert_eq!(sent[1].commit.as_deref(), Some(sha_a.as_str()));

    // Attempt 2: Re-route ticket and replay TrackReview + direct ReviewReady for same SHA -> 0 duplicates
    fixture.tracker.0.lock().unwrap().tickets[0]
        .labels
        .push("meloetta".into());
    step(100).await;
    let replay = fixture.launch().await;
    replay
        .events
        .send(SessionEvent::TrackReview {
            key: replay.run.key,
            target: ReviewTarget {
                number: 42,
                pull_url: pull_url.clone(),
                commit: sha_a.clone(),
            },
        })
        .unwrap();
    replay.finish.send(Outcome::ReviewReady).unwrap();
    step(0).await;
    assert_eq!(notifier.snapshot().len(), 2);

    // Attempt 3: New revision on new SHA sha_c -> emits PrPublished then ReviewReady
    step(100).await;
    let revised = fixture.launch().await;
    revised
        .events
        .send(SessionEvent::TrackReview {
            key: revised.run.key,
            target: ReviewTarget {
                number: 42,
                pull_url: pull_url.clone(),
                commit: sha_c.clone(),
            },
        })
        .unwrap();
    revised.finish.send(Outcome::ReviewReady).unwrap();
    fixture.tracker.0.lock().unwrap().tickets[0].labels.clear();
    step(50).await;

    let sent = notifier.snapshot();
    assert_eq!(sent.len(), 4, "{sent:?}");
    assert_eq!(sent[2].kind, NotificationKind::PrPublished);
    assert_eq!(sent[2].commit.as_deref(), Some(sha_c.as_str()));
    assert_eq!(sent[3].kind, NotificationKind::ReviewReady);
    assert_eq!(sent[3].commit.as_deref(), Some(sha_c.as_str()));
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn notifications_optional_events_default_off_and_emit_when_subscribed() {
    // 1. With defaults [PrPublished, ReviewReady], optional events produce 0 notifications
    {
        let defaults = Arc::new(RecordingNotifier::new(vec![
            NotificationKind::PrPublished,
            NotificationKind::ReviewReady,
        ]));
        let (temp, workspaces, workflow) = workspace_fixture(100, 1);
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = vec![ticket("GH-opt-off", 1)];
        let (launch, launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session: false,
                review: None,
            },
        )
        .with_notifier(defaults.clone());
        let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);
        let attempt = fixture.launch().await;
        attempt
            .finish
            .send(Outcome::Permanent("antigravity_permission_denied"))
            .unwrap();
        step(50).await;
        assert!(defaults.snapshot().is_empty());
        fixture.stop().await;
    }

    // 2. ci_failed + review_pull_blocked + Permanent + max_failures_reached
    {
        let notifier = Arc::new(RecordingNotifier::new(vec![
            NotificationKind::CiFailed,
            NotificationKind::AttemptFailed,
        ]));
        let (temp, workspaces, _) = workspace_fixture(100, 1);
        let path = temp.path().join("WORKFLOW.md");
        let config = std::fs::read_to_string(&path)
            .unwrap()
            .replace(
                "polling:",
                "github_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\npolling:",
            )
            .replace(
                "  max_turns: 1",
                "  max_turns: 1\n  max_consecutive_failures: 2",
            );
        let workflow = Workflow::parse(&config).unwrap();
        let tracker = FakeTracker::default();
        let mut t1 = ticket("GH-ci", 1);
        t1.url = Some("https://github.com/test/project/issues/101".into());
        let mut t2 = ticket("GH-perm", 2);
        t2.url = Some("https://github.com/test/project/issues/102".into());
        let mut t3 = ticket("GH-maxfail", 3);
        t3.url = Some("https://github.com/test/project/issues/103".into());
        tracker.0.lock().unwrap().tickets = vec![t1, t2, t3];
        let checks = Arc::new(Mutex::new(VecDeque::from([
            ReviewCheck {
                ci: Some(CiObservation {
                    status: CiStatus::Failed,
                    observed_at: time::OffsetDateTime::now_utc(),
                    run_url: Some("https://github.com/test/project/actions/runs/999".into()),
                }),
                outcome: ReviewOutcome::Failed,
            },
            ReviewCheck {
                ci: None,
                outcome: ReviewOutcome::Blocked,
            },
        ])));
        let (launch, launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session: false,
                review: Some(FakeReview {
                    tracker: tracker.clone(),
                    checks,
                    base_syncs: Arc::new(Mutex::new(0)),
                    ready: Arc::new(Mutex::new(Vec::new())),
                }),
            },
        )
        .with_notifier(notifier.clone());
        let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);

        // t1: CI failure -> emits ci_failed with run_url
        let first = fixture.launch().await;
        assert_eq!(first.run.ticket.id, "GH-ci");
        first
            .events
            .send(SessionEvent::TrackReview {
                key: first.run.key,
                target: ReviewTarget {
                    number: 42,
                    pull_url: "https://github.com/test/project/pull/42".into(),
                    commit: "a".repeat(40),
                },
            })
            .unwrap();
        first
            .finish
            .send(Outcome::Transient("review_handoff_pending"))
            .unwrap();
        step(0).await;

        // While t1 awaits CI, t2 runs and fails permanently
        step(100).await;
        let second = fixture.launch().await;
        assert_eq!(second.run.ticket.id, "GH-perm");
        second
            .finish
            .send(Outcome::Permanent("antigravity_permission_denied"))
            .unwrap();
        step(0).await;

        // t3 runs and hits max_consecutive_failures (2)
        step(100).await;
        let third_1 = fixture.launch().await;
        assert_eq!(third_1.run.ticket.id, "GH-maxfail");
        third_1.finish.send(Outcome::Transient("boom_1")).unwrap();
        step(0).await;
        step(10_000).await;
        let third_2 = fixture.launch().await;
        assert_eq!(third_2.run.ticket.id, "GH-maxfail");
        third_2.finish.send(Outcome::Transient("boom_2")).unwrap();
        step(0).await;

        // Advance to trigger t1's follow_review -> Failed (ci_failed), then retry t1 -> TrackReview -> Blocked
        step(20_000).await;
        step(10_000).await;
        let t1_retry = fixture.launch().await;
        assert_eq!(t1_retry.run.ticket.id, "GH-ci");
        t1_retry
            .events
            .send(SessionEvent::TrackReview {
                key: t1_retry.run.key,
                target: ReviewTarget {
                    number: 42,
                    pull_url: "https://github.com/test/project/pull/42".into(),
                    commit: "a".repeat(40),
                },
            })
            .unwrap();
        t1_retry
            .finish
            .send(Outcome::Transient("review_handoff_pending"))
            .unwrap();
        step(0).await;
        step(30_000).await;

        let sent = notifier.snapshot();
        assert!(
            sent.iter().any(|event| {
                event.kind == NotificationKind::AttemptFailed
                    && event.issue_id.as_deref() == Some("GH-perm")
                    && event.reason.as_deref() == Some("antigravity_permission_denied")
                    && event.issue_url.as_deref()
                        == Some("https://github.com/test/project/issues/102")
            }),
            "{sent:?}"
        );
        assert!(
            sent.iter().any(|event| {
                event.kind == NotificationKind::AttemptFailed
                    && event.issue_id.as_deref() == Some("GH-maxfail")
                    && event.reason.as_deref() == Some("max_failures_reached")
            }),
            "{sent:?}"
        );
        assert!(
            sent.iter().any(|event| {
                event.kind == NotificationKind::CiFailed
                    && event.issue_id.as_deref() == Some("GH-ci")
                    && event.run_url.as_deref()
                        == Some("https://github.com/test/project/actions/runs/999")
                    && event.pull_url.as_deref() == Some("https://github.com/test/project/pull/42")
            }),
            "{sent:?}"
        );
        assert!(
            sent.iter().any(|event| {
                event.kind == NotificationKind::AttemptFailed
                    && event.issue_id.as_deref() == Some("GH-ci")
                    && event.reason.as_deref() == Some("review_pull_blocked")
                    && event.pull_url.as_deref() == Some("https://github.com/test/project/pull/42")
            }),
            "{sent:?}"
        );
        fixture.stop().await;
    }

    // 3. quota_wait deduplicated per due_at across poll cycles and tickets, re-emitted on new due_at
    {
        let notifier = Arc::new(RecordingNotifier::new(vec![NotificationKind::QuotaWait]));
        let (temp, workspaces, _) = workspace_fixture(100, 1);
        let path = temp.path().join("WORKFLOW.md");
        let config = std::fs::read_to_string(&path).unwrap().replace(
            "  max_concurrent_agents: 1",
            "  kind: codex\n  fallback: [antigravity]\n  max_concurrent_agents: 2",
        );
        let workflow = Workflow::parse(&config).unwrap();
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = vec![ticket("GH-q1", 1), ticket("GH-q2", 2)];
        let (launch, launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session: false,
                review: None,
            },
        )
        .with_notifier(notifier.clone());
        let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);

        let a1 = fixture.launch().await;
        let a2 = fixture.launch().await;
        let first_reset = time::OffsetDateTime::now_utc() + time::Duration::seconds(30);
        // Only codex suspended first -> antigravity still available -> no quota_wait yet
        a1.finish
            .send(Outcome::QuotaExhausted(Some(first_reset)))
            .unwrap();
        step(50).await;
        assert!(notifier.snapshot().is_empty());

        // Fallback antigravity runs and also exhausts quota -> all configured agents suspended!
        let fallback_run = fixture.launch().await;
        assert_eq!(fallback_run.run.agent_kind, AgentKind::Antigravity);
        fallback_run
            .finish
            .send(Outcome::QuotaExhausted(Some(first_reset)))
            .unwrap();
        a2.finish
            .send(Outcome::QuotaExhausted(Some(first_reset)))
            .unwrap();
        step(50).await;

        let sent_first = notifier.snapshot();
        assert_eq!(sent_first.len(), 1, "{sent_first:?}");
        assert_eq!(sent_first[0].kind, NotificationKind::QuotaWait);
        assert!(sent_first[0].issue_id.is_none());
        let first_due_at = sent_first[0].due_at.clone().unwrap();

        // Additional poll cycles and a third ticket arriving during same due_at -> still 1 notification
        fixture
            .tracker
            .0
            .lock()
            .unwrap()
            .tickets
            .push(ticket("GH-q3", 3));
        step(500).await;
        assert_eq!(notifier.snapshot().len(), 1);

        // Withdraw GH-q2 and GH-q3 so only GH-q1 retries after cooldown elapses
        fixture.tracker.0.lock().unwrap().tickets.truncate(1);
        step(31_000).await;
        let next_a = fixture.launch().await;
        let second_reset = time::OffsetDateTime::now_utc() + time::Duration::seconds(90);
        next_a
            .finish
            .send(Outcome::QuotaExhausted(Some(second_reset)))
            .unwrap();
        step(0).await;
        let next_fallback = fixture.launch().await;
        next_fallback
            .finish
            .send(Outcome::QuotaExhausted(Some(second_reset)))
            .unwrap();
        step(50).await;

        let sent_second = notifier.snapshot();
        assert_eq!(sent_second.len(), 2, "{sent_second:?}");
        assert_ne!(
            sent_second[1].due_at.as_deref(),
            Some(first_due_at.as_str())
        );
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn notifications_hot_reload_applies_valid_changes_and_retains_last_good_on_invalid() {
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let base_config = std::fs::read_to_string(&path).unwrap();
    let with_events =
        |section: &str| base_config.replacen("\n---\n", &format!("\n{section}---\n"), 1);
    std::fs::write(
        &path,
        with_events(
            "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    events: [pr_published]\n",
        ),
    )
    .unwrap();

    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("GH-r1", 1)];
    let (launch, launches) = mpsc::unbounded_channel();
    let recorded = Arc::new(Mutex::new(Vec::<NotificationEvent>::new()));
    let recorded_for_cfg = recorded.clone();
    let tracker_for_cfg = tracker.clone();

    let runner = Orchestrator::from_workflow_with_notifier(path.clone(), move |workflow| {
        let settings = &workflow.settings;
        let workspaces = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
            .map_err(|error| error.to_string())?;
        let notifier = settings
            .notifications
            .as_ref()
            .and_then(|n| n.ntfy.as_ref())
            .map(|ntfy| {
                let events = ntfy.events.clone();
                let mut rec = RecordingNotifier::new(events);
                rec.events = recorded_for_cfg.clone();
                Arc::new(rec) as Arc<dyn Notifier>
            });
        Ok((
            workspaces,
            tracker_for_cfg.clone(),
            FakeAgent {
                launches: launch.clone(),
                announce_session: false,
                review: None,
            },
            notifier,
        ))
    })
    .unwrap();

    let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);

    // 1. Initial config only subscribes to pr_published -> Permanent failure is ignored
    let r1 = fixture.launch().await;
    r1.finish.send(Outcome::Permanent("initial_fail")).unwrap();
    step(50).await;
    assert!(recorded.lock().unwrap().is_empty());

    // 2. Valid reload enabling attempt_failed applies immediately to next notification
    fixture.replace_workflow(&with_events(
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    events: [pr_published, attempt_failed]\n",
    ));
    fixture
        .tracker
        .0
        .lock()
        .unwrap()
        .tickets
        .push(ticket("GH-r2", 2));
    step(100).await;
    let r2 = fixture.launch().await;
    assert_eq!(r2.run.ticket.id, "GH-r2");
    r2.finish.send(Outcome::Permanent("reloaded_fail")).unwrap();
    step(50).await;
    assert_eq!(recorded.lock().unwrap().len(), 1);
    assert_eq!(
        recorded.lock().unwrap()[0].reason.as_deref(),
        Some("reloaded_fail")
    );

    // 3. Invalid reload is rejected while retaining the last valid notifier for running work
    fixture
        .tracker
        .0
        .lock()
        .unwrap()
        .tickets
        .push(ticket("GH-r3", 3));
    step(100).await;
    let r3 = fixture.launch().await;
    assert_eq!(r3.run.ticket.id, "GH-r3");
    fixture.replace_workflow(&with_events(
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    timeout_ms: 0\n",
    ));
    // Trigger a poll tick so the orchestrator actually attempts and rejects the invalid reload
    step(100).await;
    r3.finish
        .send(Outcome::Permanent("after_invalid_reload"))
        .unwrap();
    step(50).await;
    assert_eq!(recorded.lock().unwrap().len(), 2);
    assert_eq!(
        recorded.lock().unwrap()[1].reason.as_deref(),
        Some("after_invalid_reload")
    );

    // 4. Valid reload removing notifications disables subsequent notifications
    fixture.replace_workflow(&base_config);
    fixture
        .tracker
        .0
        .lock()
        .unwrap()
        .tickets
        .push(ticket("GH-r4", 4));
    step(100).await;
    let r4 = fixture.launch().await;
    assert_eq!(r4.run.ticket.id, "GH-r4");
    r4.finish.send(Outcome::Permanent("disabled_fail")).unwrap();
    step(50).await;
    assert_eq!(recorded.lock().unwrap().len(), 2);

    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn notifications_saturation_failures_and_timeouts_do_not_block_orchestration_and_redact_logs()
{
    let capture = capture_logs();

    // 1. Saturation (capacity = 1) + error redaction without blocking orchestration
    {
        let gate = Arc::new(tokio::sync::Notify::new());
        let secret_token = "tk_orch_secret_never_log";
        let secret_url = "https://ntfy.example/orch-secret-topic-xyz";
        let mut rec = RecordingNotifier::new(vec![NotificationKind::PrPublished]);
        rec.gate = Some(gate.clone());
        rec.failure = Some(format!(
            "connect error for {secret_url} Authorization: Bearer {secret_token}"
        ));
        let notifier = Arc::new(rec);

        let (temp, workspaces, _) = workspace_fixture(100, 1);
        let path = temp.path().join("WORKFLOW.md");
        let config = std::fs::read_to_string(&path)
            .unwrap()
            .replace("  max_concurrent_agents: 1", "  max_concurrent_agents: 3");
        let workflow = Workflow::parse(&config).unwrap();
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = vec![
            ticket("GH-sat-1", 1),
            ticket("GH-sat-2", 2),
            ticket("GH-sat-3", 3),
        ];
        let (launch, mut launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces,
            tracker,
            SecretFakeAgent {
                inner: FakeAgent {
                    launches: launch,
                    announce_session: false,
                    review: None,
                },
                secrets: SecretRedactor::new([secret_token.into(), secret_url.into()]),
            },
        )
        .with_notifier(notifier.clone())
        .with_notification_capacity(1);
        let (shutdown, receiver) = watch::channel(false);
        let task = tokio::spawn(runner.run(receiver));
        let _temp = temp;

        let l1 = wait_for_launch(&mut launches).await;
        let l2 = wait_for_launch(&mut launches).await;
        let l3 = wait_for_launch(&mut launches).await;
        let admitted_id = l1.run.ticket.id.clone();
        let dropped_a_id = l2.run.ticket.id.clone();
        let dropped_b_id = l3.run.ticket.id.clone();

        // Finish l1 first so it deterministically acquires the single permit and blocks on `gate`
        l1.finish.send(Outcome::HandedOff).unwrap();
        step(0).await;
        l2.finish.send(Outcome::HandedOff).unwrap();
        l3.finish.send(Outcome::HandedOff).unwrap();
        step(0).await;
        step(20).await;

        // Orchestration did NOT block: only 1 notification was admitted; 2 were dropped immediately
        assert_eq!(notifier.snapshot().len(), 1);
        for dropped_id in [&dropped_a_id, &dropped_b_id] {
            let dropped = capture.events(dropped_id);
            assert!(
                dropped.iter().any(|entry| {
                    entry["fields"]["event"] == "notification_dropped"
                        && entry["fields"]["reason"] == "notification_queue_full"
                }),
                "expected notification_dropped warning for {dropped_id}: {dropped:?}"
            );
        }

        // Release blocked notification -> fails and logs redacted `notification_failed`
        gate.notify_one();
        step(50).await;

        let failed_logs = capture.events(&admitted_id);
        let failed = failed_logs
            .iter()
            .find(|entry| entry["fields"]["event"] == "notification_failed")
            .expect("expected notification_failed warning");
        assert_eq!(failed["fields"]["issue_id"], admitted_id);
        assert_eq!(failed["fields"]["issue_identifier"], admitted_id);
        let serialized = failed.to_string();
        assert!(!serialized.contains(secret_token), "{serialized}");
        assert!(
            !serialized.contains("orch-secret-topic-xyz"),
            "{serialized}"
        );
        shutdown.send(true).unwrap();
        timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap();
    }

    // 2. Notification timeout logs `notification_failed` with reason = "notification_timeout" without blocking
    {
        let mut slow = RecordingNotifier::new(vec![NotificationKind::PrPublished]);
        slow.timeout = Duration::from_millis(50);
        slow.sleep_for = Some(Duration::from_secs(5));
        let notifier = Arc::new(slow);

        let (temp, workspaces, workflow) = workspace_fixture(100, 1);
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = vec![ticket("GH-timeout-1", 1)];
        let (launch, launches) = mpsc::unbounded_channel();
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent {
                launches: launch,
                announce_session: false,
                review: None,
            },
        )
        .with_notifier(notifier);
        let mut fixture = Fixture::spawn(temp, workspaces, tracker, launches, runner);
        let l1 = fixture.launch().await;
        l1.finish.send(Outcome::HandedOff).unwrap();
        step(0).await;
        step(100).await;

        let logs = capture.events("GH-timeout-1");
        assert!(
            logs.iter().any(|entry| {
                entry["fields"]["event"] == "notification_failed"
                    && entry["fields"]["reason"] == "notification_timeout"
                    && entry["fields"]["issue_identifier"] == "GH-timeout-1"
            }),
            "{logs:?}"
        );
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn reassignment_stops_active_work_and_prevents_retry_until_routable_again() {
    let mut fixture = Fixture::new(vec![ticket("assigned", 1)]);
    let first = fixture.launch().await;
    // The tracker exposes assignment changes through dispatchable.
    fixture.tracker.0.lock().unwrap().tickets[0].dispatchable = false;
    step(100).await;
    assert!(*first.stop.borrow());
    first.finish.send(Outcome::Cancelled).unwrap();
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());

    fixture.tracker.0.lock().unwrap().tickets[0].dispatchable = true;
    step(100).await;
    let second = fixture.launch().await;
    second.finish.send(Outcome::Transient("fixture")).unwrap();
    step(0).await;
    fixture.tracker.0.lock().unwrap().tickets[0].dispatchable = false;
    step(10_000).await;
    assert!(fixture.launches.try_recv().is_err());
    {
        let mut state = fixture.tracker.0.lock().unwrap();
        state.tickets[0].dispatchable = true;
        state.tickets[0].labels.clear();
    }
    step(100).await;
    assert!(fixture.launches.try_recv().is_err());
    fixture.tracker.0.lock().unwrap().tickets[0]
        .labels
        .push("meloetta".into());
    step(100).await;
    fixture
        .launch()
        .await
        .finish
        .send(Outcome::Permanent("fixture"))
        .unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn automatic_review_corrects_then_hands_off_only_the_new_sha() {
    use meloetta::agent::Verdict;
    let (mut fixture, _, checks) = configured_review_fixture(
        vec![ticket("first", 1)],
        (0..4).map(|_| review_check(ReviewOutcome::Ready, None)),
        "\n    automatic: {agent: codex, instructions: 'audit indépendant', max_rounds: 2}",
    );
    let dev = fixture.launch().await;
    let path = dev.run.cwd.clone();
    assert!(dev.run.review_target.is_none());
    track_published(dev).await;
    step(30_000).await;
    let first = fixture.launch().await;
    assert!(first.run.prompt.contains("audit indépendant"));
    assert_eq!(first.run.review_target.unwrap().commit, "a".repeat(40));
    first
        .finish
        .send(Outcome::Reviewed {
            verdict: Verdict::ChangesRequested,
            observations: "corriger le tri".into(),
        })
        .unwrap();
    step(0).await;
    step(30_000).await;
    let fix = fixture.launch().await;
    assert_eq!(fix.run.cwd, path);
    assert!(fix.run.review_target.is_none());
    assert!(fix.run.prompt.contains("corriger le tri"));
    let target = ReviewTarget {
        commit: "c".repeat(40),
        ..review_target()
    };
    fix.events
        .send(SessionEvent::TrackReview {
            key: fix.run.key,
            target,
        })
        .unwrap();
    fix.finish.send(Outcome::Completed).unwrap();
    step(0).await;
    step(30_000).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.review_target.unwrap().commit, "c".repeat(40));
    second
        .finish
        .send(Outcome::Reviewed {
            verdict: Verdict::Approve,
            observations: "tri vérifié".into(),
        })
        .unwrap();
    step(0).await;
    assert_eq!(checks.lock().unwrap().len(), 1);
    step(30_000).await;
    assert!(checks.lock().unwrap().is_empty());
    assert!(
        fixture.tracker.0.lock().unwrap().tickets[0]
            .labels
            .is_empty()
    );
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn automatic_review_stops_at_limit_or_missing_verdict() {
    for outcome in [
        Outcome::Completed,
        Outcome::Reviewed {
            verdict: meloetta::agent::Verdict::ChangesRequested,
            observations: "fix".into(),
        },
    ] {
        let (mut fixture, _, _) = configured_review_fixture(
            vec![ticket("first", 1)],
            [review_check(ReviewOutcome::Ready, None)],
            "\n    automatic: {agent: codex, instructions: audit, max_rounds: 1}",
        );
        track_published(fixture.launch().await).await;
        step(30_000).await;
        fixture.launch().await.finish.send(outcome).unwrap();
        step(0).await;
        step(30_000).await;
        step(500).await;
        assert!(fixture.launches.is_empty());
        assert_eq!(
            fixture.tracker.0.lock().unwrap().tickets[0].labels,
            ["meloetta"]
        );
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn automatic_review_restart_rechecks_approval_without_another_agent() {
    for outcome in [
        ReviewOutcome::Ready,
        ReviewOutcome::Changed,
        ReviewOutcome::Blocked,
    ] {
        let policy = meloetta::workflow::AutomaticReviewSettings {
            agent: AgentKind::Codex,
            fallback: Vec::new(),
            instructions: "audit".into(),
            max_rounds: 1.try_into().unwrap(),
        };
        let (fixture, publication) =
            queue_review_before_restart(Some("test/rotom"), Some(policy)).await;
        let review = FakeReview {
            tracker: fixture.tracker.clone(),
            checks: Arc::new(Mutex::new(VecDeque::from([
                review_check(ReviewOutcome::Ready, None),
                review_check(outcome.clone(), None),
            ]))),
            base_syncs: Arc::default(),
            ready: Arc::default(),
        };
        let configure = |w: &mut Workflow| w.settings.github_publish = Some(publication.clone());
        let (mut fixture, _) = fixture.reboot(configure, Some(review.clone())).await;
        step(0).await;
        step(31_000).await;
        let reviewer = fixture.launch().await;
        assert!(reviewer.run.review_target.is_some());
        reviewer
            .finish
            .send(Outcome::Reviewed {
                verdict: meloetta::agent::Verdict::Approve,
                observations: "OK".into(),
            })
            .unwrap();
        step(0).await;
        let (fixture, _) = fixture.reboot(configure, Some(review.clone())).await;
        step(0).await;
        step(31_000).await;
        assert!(review.checks.lock().unwrap().is_empty());
        assert_eq!(
            fixture.tracker.0.lock().unwrap().tickets[0]
                .labels
                .is_empty(),
            outcome == ReviewOutcome::Ready
        );
        assert!(fixture.launches.is_empty());
        let (fixture, _) = fixture.reboot(configure, Some(review)).await;
        step(0).await;
        if outcome == ReviewOutcome::Blocked {
            step(31_000).await;
            assert!(fixture.launches.is_empty());
        }
        fixture.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn automatic_review_quota_preserves_the_reviewer_and_round() {
    let (mut fixture, _, checks) = configured_review_fixture(
        vec![ticket("first", 1)],
        (0..2).map(|_| review_check(ReviewOutcome::Ready, None)),
        "\n    automatic: {agent: codex, instructions: audit, max_rounds: 1}",
    );
    track_published(fixture.launch().await).await;
    step(30_000).await;
    let reviewer = fixture.launch().await;
    reviewer.finish.send(Outcome::QuotaExhausted(None)).unwrap();
    step(0).await;
    step(9_000).await;
    assert!(fixture.launches.is_empty());
    step(1_100).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.agent_kind, reviewer.run.agent_kind);
    assert_eq!(
        resumed.run.review_target.unwrap().commit,
        reviewer.run.review_target.unwrap().commit
    );
    resumed
        .finish
        .send(Outcome::Reviewed {
            verdict: meloetta::agent::Verdict::Approve,
            observations: "OK".into(),
        })
        .unwrap();
    step(0).await;
    step(30_000).await;
    assert!(checks.lock().unwrap().is_empty());
    assert!(
        fixture.tracker.0.lock().unwrap().tickets[0]
            .labels
            .is_empty()
    );
    fixture.stop().await;
}

struct PublishingAgent {
    inner: FakeAgent,
    kinds: &'static [AgentKind],
}

impl Agent for PublishingAgent {
    fn supports_publication(&self, kind: AgentKind) -> bool {
        self.kinds.contains(&kind)
    }

    async fn check_ready_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        reactivating: bool,
    ) -> ReviewOutcome {
        self.inner
            .check_ready_review(ticket, cwd, target, reactivating)
            .await
    }

    async fn reactivate_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        conflict: Option<&MergeConflict>,
    ) -> Result<bool, ReviewOutcome> {
        self.inner
            .reactivate_review(ticket, cwd, target, conflict)
            .await
    }

    async fn inspect_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        self.inner.inspect_review(ticket, cwd, target).await
    }

    async fn follow_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Option<ReviewCheck> {
        self.inner.follow_review(ticket, cwd, target).await
    }

    async fn sync_review_base(
        &self,
        cwd: &Path,
        conflict: &MergeConflict,
    ) -> Result<String, String> {
        self.inner.sync_review_base(cwd, conflict).await
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        self.inner.run(run, stop, events)
    }
}

fn review_fallback_fixture(
    publish: &'static [AgentKind],
    checks: impl IntoIterator<Item = ReviewCheck>,
) -> (Fixture, Router, Arc<Mutex<VecDeque<ReviewCheck>>>) {
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let content = std::fs::read_to_string(&path).unwrap().replacen(
        "\nagent:\n",
        "\ngithub_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\n    automatic:\n      agent: codex\n      fallback: [grok]\n      instructions: audit\n      max_rounds: 1\nagent:\n  fallback: [grok, antigravity]\n",
        1,
    );
    std::fs::write(&path, content).unwrap();
    let tracker = FakeTracker::default();
    tracker.0.lock().unwrap().tickets = vec![ticket("first", 1)];
    let (sender, launches) = mpsc::unbounded_channel();
    let checks = Arc::new(Mutex::new(checks.into_iter().collect()));
    let review = FakeReview {
        tracker: tracker.clone(),
        checks: checks.clone(),
        base_syncs: Arc::default(),
        ready: Arc::default(),
    };
    let mut runner = Orchestrator::from_workflow(path, move |workflow| {
        let settings = &workflow.settings.workspace;
        Ok((
            Workspaces::new(&settings.root, &settings.source).unwrap(),
            review.tracker.clone(),
            PublishingAgent {
                inner: FakeAgent {
                    launches: sender.clone(),
                    announce_session: false,
                    review: Some(review.clone()),
                },
                kinds: publish,
            },
        ))
    })
    .unwrap();
    let router = runner.enable_dashboard().router();
    (
        Fixture::spawn(temp, workspaces, tracker, launches, runner),
        router,
        checks,
    )
}

#[tokio::test(start_paused = true)]
async fn automatic_review_quota_uses_the_fallback_without_spending_the_round() {
    let (mut fixture, dashboard, checks) = review_fallback_fixture(
        &[AgentKind::Codex, AgentKind::Grok],
        (0..2).map(|_| review_check(ReviewOutcome::Ready, None)),
    );
    track_published(fixture.launch().await).await;
    step(30_000).await;
    let reviewer = fixture.launch().await;
    assert_eq!(reviewer.run.agent_kind, AgentKind::Codex);
    let commit = reviewer.run.review_target.clone().unwrap().commit;
    reviewer
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::seconds(60),
        )))
        .unwrap();
    let fallback = fixture.launch().await;
    assert_eq!(fallback.run.agent_kind, AgentKind::Grok);
    assert_eq!(fallback.run.review_target.clone().unwrap().commit, commit);
    assert!(fallback.run.prompt.contains("audit"));
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["running"][0]["resumed_from"], "codex");
    assert_eq!(
        state["running"][0]["resume_reason"],
        "agent_quota_exhausted"
    );
    fallback
        .finish
        .send(Outcome::Reviewed {
            verdict: meloetta::agent::Verdict::Approve,
            observations: "OK".into(),
        })
        .unwrap();
    step(0).await;
    step(30_000).await;
    assert!(checks.lock().unwrap().is_empty());
    assert!(
        fixture.tracker.0.lock().unwrap().tickets[0]
            .labels
            .is_empty()
    );
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn automatic_review_quota_skips_a_fallback_that_cannot_publish() {
    let (mut fixture, dashboard, _) = review_fallback_fixture(
        &[AgentKind::Codex],
        [review_check(ReviewOutcome::Ready, None)],
    );
    track_published(fixture.launch().await).await;
    step(30_000).await;
    let reviewer = fixture.launch().await;
    let commit = reviewer.run.review_target.clone().unwrap().commit;
    reviewer
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::seconds(40),
        )))
        .unwrap();
    step(0).await;
    step(20_000).await;
    assert!(fixture.launches.try_recv().is_err());
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["reason"], "agent_quota_wait");
    assert_eq!(state["retrying"][0]["agent_kind"], "codex");
    step(21_000).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.agent_kind, AgentKind::Codex);
    assert_eq!(resumed.run.review_target.unwrap().commit, commit);
    resumed.finish.send(Outcome::Permanent("stop")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn automatic_review_quota_waits_for_the_earliest_reviewer() {
    let (mut fixture, dashboard, _) = review_fallback_fixture(
        &[AgentKind::Codex, AgentKind::Grok, AgentKind::Antigravity],
        [review_check(ReviewOutcome::Ready, None)],
    );
    track_published(fixture.launch().await).await;
    step(30_000).await;
    let reviewer = fixture.launch().await;
    assert_eq!(reviewer.run.agent_kind, AgentKind::Codex);
    let commit = reviewer.run.review_target.clone().unwrap().commit;
    reviewer
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::seconds(120),
        )))
        .unwrap();
    let fallback = fixture.launch().await;
    assert_eq!(fallback.run.agent_kind, AgentKind::Grok);
    fallback
        .finish
        .send(Outcome::QuotaExhausted(Some(
            time::OffsetDateTime::now_utc() + time::Duration::seconds(30),
        )))
        .unwrap();
    step(0).await;
    step(20_000).await;
    assert!(fixture.launches.try_recv().is_err());
    let state = dashboard_json(&dashboard, "/api/v1/state").await;
    assert_eq!(state["retrying"][0]["reason"], "agent_quota_wait");
    assert_eq!(state["retrying"][0]["agent_kind"], "grok");
    step(15_000).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.agent_kind, AgentKind::Grok);
    assert_eq!(resumed.run.review_target.unwrap().commit, commit);
    resumed.finish.send(Outcome::Permanent("stop")).unwrap();
    fixture.stop().await;
}

#[tokio::test(start_paused = true)]
async fn issue_images_reach_the_prompt_after_prepare_and_not_during_polling() {
    let (temp, workspaces, _) = workspace_fixture(100, 1);
    let path = temp.path().join("WORKFLOW.md");
    let config = std::fs::read_to_string(&path).unwrap().replace(
        "{{ issue.description }}",
        "{{ issue.description }}{% for image in issue.attachments %}{{ image.path }}{% endfor %}",
    );
    let workflow = Workflow::parse(&config).unwrap();
    let tracker = FakeTracker::default();
    let mut issue = ticket("GH-126", 1);
    issue.description = Some("voir maquette.png".into());
    tracker.0.lock().unwrap().tickets = vec![issue];
    let mut fixture = Fixture::with_tracker(temp, workspaces, workflow, tracker, false);
    let launch = fixture.launch().await;
    assert!(
        launch
            .run
            .prompt
            .contains(".meloetta/attachments/01-maquette.png")
    );
    assert_eq!(launch.run.ticket.attachments[0].status, "available");
    assert_eq!(fixture.tracker.0.lock().unwrap().materializations, 1);
    let reads = fixture.tracker.0.lock().unwrap().reads;
    assert!(reads >= 1);
    step(100).await;
    assert!(fixture.tracker.0.lock().unwrap().reads >= reads);
    assert_eq!(fixture.tracker.0.lock().unwrap().materializations, 1);
    launch.finish.send(Outcome::Permanent("done")).unwrap();
    fixture.stop().await;
}
