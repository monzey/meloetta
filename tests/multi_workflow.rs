use meloetta::{
    agent::{Agent, Outcome, Run, SessionEvent},
    orchestrator::{DrainHandle, Orchestrator},
    tracker::{Routing, Ticket, Tracker},
    workspace::Workspaces,
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    task::JoinHandle,
    time::timeout,
};

#[derive(Default)]
struct TrackerState {
    tickets: Vec<Ticket>,
    candidate_labels: Vec<Vec<String>>,
    unavailable: bool,
}

#[derive(Clone, Default)]
struct LocalTracker(Arc<Mutex<TrackerState>>);

#[derive(Clone, Default)]
struct Logs(Arc<Mutex<Vec<u8>>>);

impl Write for Logs {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl LocalTracker {
    fn tickets(&self, tickets: Vec<Ticket>) {
        self.0.lock().unwrap().tickets = tickets;
    }
}

impl Tracker for LocalTracker {
    async fn issues_by_states(
        &self,
        states: &[String],
        routing: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        let mut data = self.0.lock().unwrap();
        if data.unavailable {
            return Err("tracker temporarily unavailable".into());
        }
        if states == ["open"] {
            data.candidate_labels.push(routing.required_labels.to_vec());
        }
        Ok(data
            .tickets
            .iter()
            .filter(|ticket| states.contains(&ticket.state))
            .cloned()
            .collect())
    }

    async fn refresh(&self, ticket: &Ticket, _: Routing<'_>) -> Result<Option<Ticket>, String> {
        let data = self.0.lock().unwrap();
        if data.unavailable {
            return Err("tracker temporarily unavailable".into());
        }
        Ok(data.tickets.iter().find(|row| row.id == ticket.id).cloned())
    }
}

struct Launch {
    run: Run,
    destination: String,
    stop: watch::Receiver<bool>,
    finish: oneshot::Sender<Outcome>,
}

struct LocalAgent {
    launches: mpsc::UnboundedSender<Launch>,
    destination: String,
    cancel_on_stop: bool,
}

impl Agent for LocalAgent {
    fn run(
        &self,
        run: Run,
        mut stop: watch::Receiver<bool>,
        _: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let launches = self.launches.clone();
        let destination = self.destination.clone();
        let cancel_on_stop = self.cancel_on_stop;
        async move {
            let (finish, outcome) = oneshot::channel();
            launches
                .send(Launch {
                    run,
                    destination,
                    stop: stop.clone(),
                    finish,
                })
                .unwrap();
            tokio::select! {
                _ = stop.wait_for(|requested| *requested), if cancel_on_stop => Outcome::Cancelled,
                result = outcome => result.unwrap_or(Outcome::Cancelled),
            }
        }
    }
}

type Scheduler = Orchestrator<LocalTracker, LocalAgent>;

struct Project {
    name: String,
    repository: String,
    path: PathBuf,
    source: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new(base: &Path, name: &str, repository: &str) -> Self {
        let source = base.join(format!("{name}-source"));
        fs::create_dir(&source).unwrap();
        git(&source, &["init", "-q"]);
        fs::write(source.join("source"), name).unwrap();
        git(&source, &["add", "source"]);
        git(
            &source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.test",
                "commit",
                "-qm",
                "Initial",
            ],
        );
        let project = Self {
            name: name.into(),
            repository: repository.into(),
            path: base.join(format!("{name}.md")),
            source,
            root: base.join(format!("{name}-copies")),
        };
        project.write(name);
        project
    }

    fn write(&self, label: &str) {
        fs::write(
            &self.path,
            format!(
                "---
tracker:
  kind: github
  provider:
    repository: {}
    token: $GH_TEST
  required_labels: [{label}]
polling:
  interval_ms: 30
workspace:
  source: {}
  root: {}
hooks:
  after_create: cat source > clone-hook
  before_run: echo {} > run-hook
agent:
  max_concurrent_agents: 2
  max_retry_backoff_ms: 400
github_publish:
  repository: publish/{}
  base: main
---
Instructions {} pour {{{{ issue.identifier }}}}",
                self.repository,
                self.source.display(),
                self.root.display(),
                self.name,
                self.name,
                self.name
            ),
        )
        .unwrap();
    }

    fn scheduler(
        &self,
        tracker: &LocalTracker,
        launches: &mpsc::UnboundedSender<Launch>,
        cancel_on_stop: bool,
    ) -> Scheduler {
        let tracker = tracker.clone();
        let launches = launches.clone();
        Scheduler::from_workflow(self.path.clone(), move |workflow| {
            let settings = &workflow.settings;
            let workspace = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
                .unwrap()
                .with_hooks(settings.hooks.clone());
            let destination = settings
                .github_publish
                .as_ref()
                .unwrap()
                .repository(settings.tracker.issue_repository())
                .to_owned();
            Ok((
                workspace,
                tracker.clone(),
                LocalAgent {
                    launches: launches.clone(),
                    destination,
                    cancel_on_stop,
                },
            ))
        })
        .unwrap()
    }

    fn verify(&self, launch: &Launch) {
        let run = &launch.run;
        assert_eq!(launch.destination, format!("publish/{}", self.name));
        assert!(run.prompt.contains(&format!(
            "Instructions {} pour {}",
            self.name, run.ticket.identifier
        )));
        assert_eq!(run.cwd, self.root.join(&run.ticket.identifier));
        assert_eq!(
            fs::read_to_string(run.cwd.join("source")).unwrap(),
            self.name
        );
        assert_eq!(
            fs::read_to_string(run.cwd.join("clone-hook")).unwrap(),
            self.name
        );
        assert_eq!(
            fs::read_to_string(run.cwd.join("run-hook")).unwrap().trim(),
            self.name
        );
    }
}

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn ticket(number: usize, labels: &[&str]) -> Ticket {
    Ticket {
        id: format!("ticket-{number}"),
        identifier: format!("GH-{number}"),
        title: format!("Ticket {number}"),
        state: "open".into(),
        dispatchable: true,
        labels: labels.iter().map(|label| (*label).into()).collect(),
        ..Ticket::default()
    }
}

struct Instance {
    shutdown: watch::Sender<bool>,
    drain: DrainHandle,
    task: JoinHandle<()>,
}

impl Instance {
    fn start(mut schedulers: Vec<Scheduler>, limit: Option<usize>) -> Self {
        let drain = Scheduler::coordinate(&mut schedulers, limit).unwrap();
        let (shutdown, receiver) = watch::channel(false);
        let task = tokio::spawn(async move {
            futures_util::future::join_all(
                schedulers
                    .into_iter()
                    .map(|scheduler| scheduler.run(receiver.clone())),
            )
            .await;
        });
        Self {
            shutdown,
            drain,
            task,
        }
    }

    async fn stop(self) {
        self.shutdown.send(true).unwrap();
        timeout(Duration::from_secs(5), self.task)
            .await
            .unwrap()
            .unwrap();
    }

    async fn drain(self) {
        self.drain.request();
        timeout(Duration::from_secs(5), self.task)
            .await
            .unwrap()
            .unwrap();
    }
}

async fn launched(rx: &mut mpsc::UnboundedReceiver<Launch>) -> Launch {
    timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap()
}

async fn idle(rx: &mut mpsc::UnboundedReceiver<Launch>) {
    assert!(
        timeout(Duration::from_millis(160), rx.recv())
            .await
            .is_err(),
        "unexpected launch"
    );
}

#[tokio::test]
async fn shared_tracker_routes_each_ticket_to_its_own_project() {
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/arceus");
    let bonsly = Project::new(directory.path(), "bonsly", "TEST/Arceus");
    let tracker = LocalTracker::default();
    tracker.tickets(vec![ticket(1, &["rotom"]), ticket(2, &["bonsly"])]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            rotom.scheduler(&tracker, &tx, true),
            bonsly.scheduler(&tracker, &tx, true),
        ],
        None,
    );
    let mut launches = [launched(&mut rx).await, launched(&mut rx).await];
    launches.sort_by_key(|launch| launch.run.ticket.id.clone());
    rotom.verify(&launches[0]);
    bonsly.verify(&launches[1]);
    {
        let data = tracker.0.lock().unwrap();
        assert!(data.candidate_labels.contains(&vec!["rotom".into()]));
        assert!(data.candidate_labels.contains(&vec!["bonsly".into()]));
    }
    drop(launches);
    instance.stop().await;
}

#[tokio::test]
async fn distinct_trackers_keep_identical_issue_ids_independent() {
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/rotom");
    let bonsly = Project::new(directory.path(), "bonsly", "test/bonsly");
    let first = LocalTracker::default();
    let second = LocalTracker::default();
    first.tickets(vec![ticket(1, &["rotom", "bonsly"])]);
    second.tickets(vec![ticket(1, &["rotom", "bonsly"])]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            rotom.scheduler(&first, &tx, true),
            bonsly.scheduler(&second, &tx, true),
        ],
        Some(2),
    );
    let mut launches = [launched(&mut rx).await, launched(&mut rx).await];
    launches.sort_by_key(|launch| launch.destination.clone());
    bonsly.verify(&launches[0]);
    rotom.verify(&launches[1]);
    assert_eq!(
        launches[0].run.ticket.identifier,
        launches[1].run.ticket.identifier
    );
    drop(launches);
    instance.stop().await;
}

#[tokio::test]
async fn ambiguous_ticket_waits_until_labels_route_to_one_workflow() {
    let logs = Logs::default();
    let writer = logs.clone();
    let _subscriber = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .json()
            .with_writer(move || writer.clone())
            .finish(),
    );
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/arceus");
    let bonsly = Project::new(directory.path(), "bonsly", "test/arceus");
    let tracker = LocalTracker::default();
    tracker.tickets(vec![ticket(1, &["rotom", "bonsly"])]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            rotom.scheduler(&tracker, &tx, true),
            bonsly.scheduler(&tracker, &tx, true),
        ],
        Some(2),
    );
    idle(&mut rx).await;
    assert!(!rotom.root.join("GH-1").exists());
    assert!(!bonsly.root.join("GH-1").exists());
    {
        let bytes = logs.0.lock().unwrap();
        let events = std::str::from_utf8(&bytes)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap());
        assert!(events.into_iter().any(|entry| {
            let fields = &entry["fields"];
            let workflows = fields["workflows"].as_str().unwrap_or_default();
            fields["event"] == "workflow_routing_ambiguous"
                && fields["tracker"] == "test/arceus"
                && fields["issue_identifier"] == "GH-1"
                && workflows.contains("rotom.md")
                && workflows.contains("bonsly.md")
        }));
    }

    tracker.tickets(vec![ticket(1, &["bonsly"])]);
    let launch = launched(&mut rx).await;
    bonsly.verify(&launch);
    idle(&mut rx).await;
    instance.stop().await;
}

#[tokio::test]
async fn relabelled_running_ticket_keeps_the_claim_until_its_worker_exits() {
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/arceus");
    let bonsly = Project::new(directory.path(), "bonsly", "test/arceus");
    let tracker = LocalTracker::default();
    tracker.tickets(vec![ticket(1, &["rotom"])]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            rotom.scheduler(&tracker, &tx, false),
            bonsly.scheduler(&tracker, &tx, true),
        ],
        Some(2),
    );
    let mut initial = launched(&mut rx).await;
    rotom.verify(&initial);

    tracker.tickets(vec![ticket(1, &["bonsly"])]);
    timeout(Duration::from_secs(5), initial.stop.wait_for(|stop| *stop))
        .await
        .unwrap()
        .unwrap();
    idle(&mut rx).await;
    initial.finish.send(Outcome::Cancelled).unwrap();
    let next = launched(&mut rx).await;
    bonsly.verify(&next);
    instance.stop().await;
}

#[tokio::test]
async fn reload_suspends_an_ambiguous_attempt_and_resumes_its_existing_copy() {
    let directory = tempfile::tempdir().unwrap();
    let bonsly = Project::new(directory.path(), "bonsly", "test/arceus");
    let rotom = Project::new(directory.path(), "rotom", "test/arceus");
    let tracker = LocalTracker::default();
    tracker.tickets(vec![ticket(1, &["rotom"])]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            bonsly.scheduler(&tracker, &tx, true),
            rotom.scheduler(&tracker, &tx, true),
        ],
        Some(2),
    );
    let mut before = launched(&mut rx).await;
    rotom.verify(&before);
    fs::write(before.run.cwd.join("progress"), "in progress").unwrap();

    bonsly.write("rotom");
    timeout(Duration::from_secs(5), before.stop.wait_for(|stop| *stop))
        .await
        .unwrap()
        .unwrap();
    idle(&mut rx).await;
    bonsly.write("bonsly");
    let after = launched(&mut rx).await;
    assert_eq!(before.run.cwd, after.run.cwd);
    assert_eq!(
        fs::read_to_string(after.run.cwd.join("progress")).unwrap(),
        "in progress"
    );
    instance.stop().await;
}

#[tokio::test]
async fn instance_limit_and_drain_apply_to_distinct_workflows() {
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/rotom");
    let bonsly = Project::new(directory.path(), "bonsly", "test/bonsly");
    let first = LocalTracker::default();
    let second = LocalTracker::default();
    first.tickets(vec![ticket(1, &["rotom"])]);
    second.0.lock().unwrap().unavailable = true;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            rotom.scheduler(&first, &tx, true),
            bonsly.scheduler(&second, &tx, true),
        ],
        Some(1),
    );
    let initial = launched(&mut rx).await;
    rotom.verify(&initial);
    second.tickets(vec![ticket(1, &["bonsly"])]);
    second.0.lock().unwrap().unavailable = false;
    idle(&mut rx).await;

    initial
        .finish
        .send(Outcome::Transient("simulated_failure"))
        .unwrap();
    let next = launched(&mut rx).await;
    bonsly.verify(&next);
    assert!(
        timeout(Duration::from_millis(550), rx.recv())
            .await
            .is_err(),
        "retry exceeded the global limit"
    );
    next.finish.send(Outcome::HandedOff).unwrap();
    let retry = launched(&mut rx).await;
    rotom.verify(&retry);
    instance.drain.request();
    retry.finish.send(Outcome::HandedOff).unwrap();
    instance.drain().await;
}

#[tokio::test]
async fn restart_in_reverse_order_keeps_an_ambiguous_retry_with_its_original_workflow() {
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/arceus");
    let bonsly = Project::new(directory.path(), "bonsly", "test/arceus");
    let tracker = LocalTracker::default();
    tracker.tickets(vec![ticket(1, &["rotom"])]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(
        vec![
            rotom.scheduler(&tracker, &tx, true),
            bonsly.scheduler(&tracker, &tx, true),
        ],
        Some(1),
    );
    let before = launched(&mut rx).await;
    rotom.verify(&before);
    fs::write(before.run.cwd.join("progress"), "resume me").unwrap();
    instance.stop().await;

    tracker.tickets(vec![ticket(1, &["rotom", "bonsly"])]);
    let restarted = Instance::start(
        vec![
            bonsly.scheduler(&tracker, &tx, true),
            rotom.scheduler(&tracker, &tx, true),
        ],
        Some(1),
    );
    idle(&mut rx).await;
    tracker.tickets(vec![ticket(1, &["rotom"])]);
    let after = launched(&mut rx).await;
    rotom.verify(&after);
    assert_eq!(before.run.cwd, after.run.cwd);
    assert_eq!(
        fs::read_to_string(after.run.cwd.join("progress")).unwrap(),
        "resume me"
    );
    assert!(after.run.prompt.contains("Reprends la tentative"));
    idle(&mut rx).await;
    restarted.stop().await;
}

#[test]
fn rejects_duplicate_workflows_and_overlapping_copy_roots() {
    let directory = tempfile::tempdir().unwrap();
    let rotom = Project::new(directory.path(), "rotom", "test/arceus");
    let mut bonsly = Project::new(directory.path(), "bonsly", "test/bonsly");
    let tracker = LocalTracker::default();
    let (tx, _) = mpsc::unbounded_channel();
    let duplicate = Scheduler::coordinate(
        &mut [
            rotom.scheduler(&tracker, &tx, true),
            rotom.scheduler(&tracker, &tx, true),
        ],
        None,
    )
    .err()
    .unwrap();
    assert!(duplicate.contains("duplicate workflow"), "{duplicate}");
    bonsly.root = rotom.root.join("nested");
    bonsly.write("bonsly");
    let overlap = Scheduler::coordinate(
        &mut [
            rotom.scheduler(&tracker, &tx, true),
            bonsly.scheduler(&tracker, &tx, true),
        ],
        None,
    )
    .err()
    .unwrap();
    assert!(overlap.contains("workspace overlap"), "{overlap}");
}

#[tokio::test]
async fn remote_workflow_updates_future_runs_and_preserves_active_copy() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::new(dir.path(), "rotom", "test/rotom");
    project.path = project.source.join("WORKFLOW.md");
    project.write("rotom");
    let commit = |path: &Path| {
        git(path, &["add", "WORKFLOW.md"]);
        git(
            path,
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "-qm",
                "workflow",
            ],
        );
    };
    commit(&project.source);
    let remote = dir.path().join("remote");
    git(dir.path(), &["clone", "rotom-source", "remote"]);
    git(
        &project.source,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    let tracker = LocalTracker::default();
    let first = ticket(1, &["rotom"]);
    tracker.tickets(vec![first.clone()]);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let instance = Instance::start(vec![project.scheduler(&tracker, &tx, true)], Some(2));
    let before = launched(&mut rx).await;
    let copy = before.run.cwd.join("source");
    fs::write(&copy, "local edit").unwrap();
    let updated = fs::read_to_string(&project.path)
        .unwrap()
        .replace("Instructions rotom", "Nouvelle consigne")
        .replace("interval_ms: 30", "interval_ms: 60")
        .replace("agent:\n", "agent:\n  max_turns: 7\n");
    fs::write(remote.join("WORKFLOW.md"), &updated).unwrap();
    commit(&remote);
    timeout(Duration::from_secs(5), async {
        while fs::read_to_string(&project.path).ok().as_ref() != Some(&updated) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    tracker.tickets(vec![first, ticket(2, &["rotom"])]);
    let after = launched(&mut rx).await;
    assert!(after.run.prompt.contains("Nouvelle consigne"));
    assert_eq!(after.run.max_turns, 7);
    assert_eq!(fs::read_to_string(copy).unwrap(), "local edit");
    assert!(!*before.stop.borrow());
    instance.stop().await;
}

#[tokio::test]
async fn refused_root_change_keeps_both_workflows_dispatching() {
    let dir = tempfile::tempdir().unwrap();
    let a = Project::new(dir.path(), "rotom", "test/rotom");
    let b = Project::new(dir.path(), "bonsly", "test/bonsly");
    let tracker = LocalTracker::default();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let schedulers = vec![
        a.scheduler(&tracker, &tx, true),
        b.scheduler(&tracker, &tx, true),
    ];
    fs::write(
        &a.path,
        fs::read_to_string(&a.path)
            .unwrap()
            .replace("rotom-copies", "other-copies"),
    )
    .unwrap();
    tracker.tickets(vec![ticket(1, &["rotom"]), ticket(2, &["bonsly"])]);
    let instance = Instance::start(schedulers, Some(2));
    let launches = [launched(&mut rx).await, launched(&mut rx).await];
    for project in [&a, &b] {
        project.verify(
            launches
                .iter()
                .find(|l| l.run.cwd.starts_with(&project.root))
                .unwrap(),
        );
    }
    assert!(!dir.path().join("other-copies").exists());
    instance.stop().await;
}
