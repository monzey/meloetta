use meloetta::{
    adapters::codex::Codex,
    agent::{Agent, Outcome, Run, SessionEvent},
    orchestrator::Orchestrator,
    tracker::{Ticket, Tracker},
    workflow::{CodexSettings, Workflow},
    workspace::Workspaces,
};
use std::{
    path::Path,
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{advance, timeout},
};

#[derive(Default)]
struct State {
    tickets: Vec<Ticket>,
    refreshes: usize,
    fail_reads: bool,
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
    async fn candidates(&self) -> Result<Vec<Ticket>, String> {
        let state = self.0.lock().unwrap();
        if state.fail_reads {
            return Err("unavailable".into());
        }
        Ok(state.tickets.clone())
    }
    async fn refresh(&self, ticket: &Ticket) -> Result<Option<Ticket>, String> {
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
        if state.fail_reads {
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
}

struct FakeAgent(mpsc::UnboundedSender<Launch>);

impl Agent for FakeAgent {
    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let sender = self.0.clone();
        async move {
            let (finish, outcome) = oneshot::channel();
            let _ = events.send(SessionEvent::Started {
                key: run.key,
                session_id: format!("fake-{}", run.key),
            });
            sender.send(Launch { run, stop, finish }).ok().unwrap();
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
    let workflow = Workflow::parse(&format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $GITHUB_TEST_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: {}\n  source: {}\npolling:\n  interval_ms: {poll_ms}\nagent:\n  max_retry_backoff_ms: 12000\n  max_turns: {max_turns}\n---\n{{{{ issue.description }}}}",
            root.display(), source.display()
        )).unwrap();
    (temp, workspaces, workflow)
}

impl Fixture {
    fn new(tickets: Vec<Ticket>) -> Self {
        let (temp, workspaces, workflow) = workspace_fixture(100, 1);
        let tracker = FakeTracker::default();
        tracker.0.lock().unwrap().tickets = tickets;
        let (launch, launches) = mpsc::unbounded_channel();
        let (shutdown, receiver) = watch::channel(false);
        let runner = Orchestrator::new(
            workflow,
            workspaces.clone(),
            tracker.clone(),
            FakeAgent(launch),
        );
        let task = tokio::spawn(runner.run(receiver));
        Self {
            _temp: temp,
            workspaces,
            tracker,
            launches,
            shutdown,
            task,
        }
    }

    async fn launch(&mut self) -> Launch {
        // Clone completion depends on real filesystem I/O. Avoid advancing a paused
        // clock while waiting for Git to finish.
        for _ in 0..2000 {
            if let Ok(launch) = self.launches.try_recv() {
                return launch;
            }
            std::thread::sleep(Duration::from_millis(1));
            tokio::task::yield_now().await;
        }
        panic!("no launch")
    }

    async fn stop(self) {
        self.shutdown.send(true).unwrap();
        timeout(Duration::from_secs(2), self.task)
            .await
            .unwrap()
            .unwrap();
    }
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
async fn validation_suspension_survives_restart_until_explicit_resume() {
    let first_ticket = ticket("first", 1);
    let second_ticket = ticket("second", 2);
    let mut fixture = Fixture::new(vec![first_ticket.clone(), second_ticket.clone()]);
    let first = fixture.launch().await;
    let copy = first.run.cwd.clone();
    std::fs::write(copy.join("in-progress"), "change").unwrap();
    first
        .finish
        .send(Outcome::ValidationBlocked {
            command: vec!["/opt/check-suite".into()],
            reason: "TCP loopback probe blocked (exit 126)".into(),
        })
        .unwrap();
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    second.finish.send(Outcome::Permanent("test")).unwrap();
    step(2_000).await;
    assert!(fixture.launches.try_recv().is_err());
    assert!(
        fixture
            .workspaces
            .validation_suspended(&first_ticket)
            .unwrap()
    );
    assert_eq!(fixture.tracker.0.lock().unwrap().tickets[0].state, "open");

    fixture.shutdown.send(true).unwrap();
    fixture.task.await.unwrap();
    let (_temp, _, workflow) = workspace_fixture(100, 1);
    let (launch, launches) = mpsc::unbounded_channel();
    let (shutdown, receiver) = watch::channel(false);
    fixture.launches = launches;
    fixture.shutdown = shutdown;
    fixture.task = tokio::spawn(
        Orchestrator::new(
            workflow,
            fixture.workspaces.clone(),
            fixture.tracker.clone(),
            FakeAgent(launch),
        )
        .run(receiver),
    );
    let second_after_restart = fixture.launch().await;
    assert_eq!(second_after_restart.run.ticket.id, "second");
    second_after_restart
        .finish
        .send(Outcome::Permanent("test"))
        .unwrap();
    let workflow_path = fixture._temp.path().join("resume.md");
    std::fs::write(
        &workflow_path,
        format!("---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [meloetta]\nworkspace:\n  root: {}\n  source: {}\n---\n",
            copy.parent().unwrap().display(), fixture._temp.path().join("source").display()),
    ).unwrap();
    let resume = Command::new(env!("CARGO_BIN_EXE_meloetta"))
        .arg("--workflow")
        .arg(&workflow_path)
        .args(["--resume", "first"])
        .env_remove("TRACKER_TOKEN")
        .output()
        .unwrap();
    assert!(
        resume.status.success(),
        "{}",
        String::from_utf8_lossy(&resume.stderr)
    );
    step(100).await;
    let resumed = fixture.launch().await;
    assert_eq!(resumed.run.cwd, copy);
    assert_eq!(
        std::fs::read_to_string(copy.join("in-progress")).unwrap(),
        "change"
    );
    resumed.finish.send(Outcome::Permanent("test")).unwrap();
    fixture.stop().await;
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
async fn validation_blockage_respects_confirmed_terminal_withdrawal() {
    let first_ticket = ticket("first", 1);
    let mut fixture = Fixture::new(vec![first_ticket.clone(), ticket("second", 2)]);
    let first = fixture.launch().await;
    fixture.tracker.0.lock().unwrap().tickets[0].state = "closed".into();
    step(100).await;
    assert!(*first.stop.borrow());
    assert!(first.run.cwd.exists());

    first
        .finish
        .send(Outcome::ValidationBlocked {
            command: vec!["/opt/check-suite".into()],
            reason: "TCP loopback probe blocked (exit 126)".into(),
        })
        .unwrap();
    step(100).await;
    let second = fixture.launch().await;
    assert_eq!(second.run.ticket.id, "second");
    assert!(!first.run.cwd.exists());
    assert!(
        fixture
            .workspaces
            .validation_suspended(&first_ticket)
            .unwrap()
    );
    second.finish.send(Outcome::Cancelled).unwrap();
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
    use std::io::{self, Write};
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);
    impl Write for Capture {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::set_global_default(subscriber).unwrap();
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
    let mut fixture = Fixture::new(vec![ticket("logging-blocked", 1)]);
    let blocked = fixture.launch().await;
    blocked
        .finish
        .send(Outcome::ValidationBlocked {
            command: vec!["/opt/check-suite".into()],
            reason: "TCP loopback probe blocked (exit 126)".into(),
        })
        .unwrap();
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
    assert!(
        fields
            .iter()
            .any(|entry| entry["event"] == "validation_blocked"
                && entry["session_id"] == "fake-1"
                && entry["issue_id"] == "logging-blocked"
                && entry["issue_identifier"] == "logging-blocked"
                && entry["command"]
                    .as_str()
                    .unwrap()
                    .contains("/opt/check-suite")
                && entry["reason"] == "TCP loopback probe blocked (exit 126)"),
        "{logs}"
    );
}
