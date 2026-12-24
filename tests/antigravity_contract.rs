use meloetta::{
    adapters::antigravity::Antigravity,
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, Outcome, Run, SessionEvent, TokenUsage,
        TurnDecision,
    },
    dashboard::fold_activity,
    orchestrator::Orchestrator,
    tracker::{Routing, Ticket, Tracker},
    workflow::{AntigravitySettings, Workflow},
    workspace::Workspaces,
};
use serde_json::json;
use std::{fs, os::unix::fs::symlink, path::Path, process::Command, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    time::{sleep, timeout},
};

const FAKE_AGY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake_antigravity.sh"
);
const STREAM_ARGS: [&str; 4] = [
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
];

fn fake_settings(directory: &Path, scenario: &str, turn_timeout_ms: u64) -> AntigravitySettings {
    let executable = directory.join("fake agy");
    // Keep the spaced name without writing the executable before spawn.
    symlink(FAKE_AGY, &executable).unwrap();
    fs::write(directory.join("scenario.txt"), scenario).unwrap();
    AntigravitySettings {
        executable,
        turn_timeout_ms,
        ..Default::default()
    }
}

fn fake(directory: &Path, scenario: &str, turn_timeout_ms: u64) -> Antigravity {
    Antigravity::new(&fake_settings(directory, scenario, turn_timeout_ms), "LANG").unwrap()
}

fn assert_argv(cwd: &Path, extra: &[&str]) {
    let argv = fs::read_to_string(cwd.join("argv.bin")).unwrap();
    assert_eq!(
        argv.split_terminator('\0').collect::<Vec<_>>(),
        [STREAM_ARGS.as_slice(), extra].concat(),
    );
}

fn run(cwd: &Path) -> Run {
    let ticket = Ticket {
        identifier: "T-1".into(),
        description: Some("first line\nsecond line ‘é’".into()),
        ..Ticket::default()
    };
    let workflow = Workflow::parse(
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $LANG\n  required_labels: [test]\nworkspace:\n  source: .\n  root: copies\n---\n{{ issue.identifier }}\n{{ issue.description }}",
    ).unwrap();
    Run {
        prepared: Default::default(),
        review_target: None,
        agent_kind: meloetta::workflow::AgentKind::Antigravity,
        key: 7,
        prompt: workflow.render(&ticket, None).unwrap(),
        ticket,
        cwd: cwd.canonicalize().unwrap(),
        max_turns: 20,
        secrets: Default::default(),
    }
}

async fn activity_events(scenario: &str) -> Vec<(Option<ActivityStep>, Option<String>)> {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(dir.path(), scenario, 5_000);
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
    let mut activity = Vec::new();
    while let Some(event) = receiver.recv().await {
        match event {
            SessionEvent::Activity {
                step, turn_summary, ..
            } if step.is_some() || turn_summary.is_some() => activity.push((step, turn_summary)),
            SessionEvent::TurnCompleted { reply, .. } => {
                reply.send(Ok(TurnDecision::Continue)).unwrap()
            }
            _ => {}
        }
    }
    assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
    activity
}

#[tokio::test]
async fn sends_rendered_prompt_and_runs_without_secrets_or_usage() {
    if std::env::var_os("MELOETTA_ANTIGRAVITY_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "sends_rendered_prompt_and_runs_without_secrets_or_usage",
            ])
            .env("MELOETTA_ANTIGRAVITY_TEST_CHILD", "1")
            .env("LANG", "custom-tracker-secret")
            .env("MELOETTA_GITHUB_TOKEN", "test-token")
            .env("MELOETTA_GITHUB_PUBLISH_TOKEN", "test-token")
            .env("GH_TOKEN", "test-token")
            .env("GITHUB_TOKEN", "test-token")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(dir.path(), "success", 5_000);
    let run = run(dir.path());
    let cwd = run.cwd.clone();
    let prompt = run.prompt.clone();
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(run, cancel, events));
    assert!(
        matches!(receiver.recv().await, Some(SessionEvent::Started { key: 7, session_id }) if session_id == "agy-test")
    );
    let mut activity = 0;
    while let Some(event) = receiver.recv().await {
        match event {
            SessionEvent::Activity { key: 7, .. } => activity += 1,
            SessionEvent::TurnCompleted { key: 7, reply } => {
                reply.send(Ok(TurnDecision::Continue)).unwrap()
            }
            _ => panic!("unexpected session event"),
        }
    }
    assert!(activity >= 2);
    assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
    assert_eq!(
        fs::read_to_string(cwd.join("cwd.txt")).unwrap().trim(),
        cwd.to_str().unwrap()
    );
    assert_eq!(
        fs::read_to_string(cwd.join("changes.txt")).unwrap(),
        "worked"
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(cwd.join("request.json")).unwrap())
            .unwrap(),
        json!({"event": "user", "message": {"content": prompt}})
    );
}

#[tokio::test]
async fn passes_only_configured_mode_and_model_to_agy() {
    for (mode, model, expected) in [
        (None, None, &[][..]),
        (Some("accept-edits"), None, &["--mode", "accept-edits"][..]),
        (None, Some("custom model"), &["--model", "custom model"][..]),
        (
            Some("auto"),
            Some("gemini-test"),
            &["--mode", "auto", "--model", "gemini-test"][..],
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let settings = AntigravitySettings {
            mode: mode.map(str::to_owned),
            model: model.map(str::to_owned),
            ..fake_settings(dir.path(), "success", 5_000)
        };
        let agent = Antigravity::new(&settings, "LANG").unwrap();
        let (_stop, cancel) = watch::channel(false);
        let (events, mut receiver) = mpsc::unbounded_channel();
        let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
        while let Some(event) = receiver.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                reply.send(Ok(TurnDecision::Continue)).unwrap();
            }
        }
        assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
        assert_argv(dir.path(), expected);
    }
}

#[derive(Clone)]
struct ReloadTracker(watch::Receiver<Vec<Ticket>>);

impl Tracker for ReloadTracker {
    async fn issues_by_states(
        &self,
        states: &[String],
        _: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        Ok(self
            .0
            .borrow()
            .iter()
            .filter(|ticket| states.contains(&ticket.state))
            .cloned()
            .collect())
    }

    async fn refresh(&self, ticket: &Ticket, _: Routing<'_>) -> Result<Option<Ticket>, String> {
        Ok(self
            .0
            .borrow()
            .iter()
            .find(|current| current.id == ticket.id)
            .cloned())
    }
}

#[tokio::test]
async fn reloads_agy_options_and_keeps_reconciling_an_invalid_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("scenario.txt"), "wait").unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "scenario.txt"][..],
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
        ][..],
    ] {
        let output = Command::new("git")
            .current_dir(&source)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let workspaces = Workspaces::new(&dir.path().join("copies"), &source).unwrap();
    let path = dir.path().join("WORKFLOW.md");
    let replace_workflow = |mode: &str, model: &str| {
        let contents = format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $LANG\n  required_labels: [test]\nworkspace:\n  source: {}\n  root: copies\npolling:\n  interval_ms: 20\nagent:\n  kind: antigravity\nantigravity:\n  executable: {}\n  mode: {mode}\n  model: {model}\n---\n",
            json!(source),
            json!(FAKE_AGY),
        );
        let replacement = path.with_extension("new");
        fs::write(&replacement, contents).unwrap();
        fs::rename(replacement, &path).unwrap();
    };
    replace_workflow("accept-edits", "old-model");
    let ticket = |id: &str| Ticket {
        id: id.into(),
        identifier: id.into(),
        title: id.into(),
        state: "open".into(),
        labels: vec!["test".into()],
        dispatchable: true,
        ..Default::default()
    };
    let mut first = ticket("first");
    let second = ticket("second");
    let first_cwd = workspaces.path(&first);
    let second_cwd = workspaces.path(&second);
    let (tickets, tracked) = watch::channel(vec![first.clone()]);
    let tracker = ReloadTracker(tracked);
    let (configured, mut configurations) = mpsc::unbounded_channel();
    let runner = Orchestrator::from_workflow(path.clone(), move |workflow| {
        let settings = &workflow.settings;
        let workspaces = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
            .map_err(|error| error.to_string())?;
        let agent = Antigravity::new(&settings.antigravity, "LANG")?;
        configured.send(()).unwrap();
        Ok((workspaces, tracker.clone(), agent))
    })
    .unwrap();
    assert_eq!(configurations.try_recv(), Ok(()));
    let (shutdown, stop) = watch::channel(false);
    let task = tokio::spawn(runner.run(stop));

    timeout(Duration::from_secs(8), async {
        let wait_until_ready = async |cwd: &Path| {
            while !cwd.join("ready.txt").is_file() {
                sleep(Duration::from_millis(10)).await;
            }
        };
        wait_until_ready(&first_cwd).await;
        assert_argv(
            &first_cwd,
            &["--mode", "accept-edits", "--model", "old-model"],
        );
        replace_workflow("auto", "new-model");
        assert_eq!(configurations.recv().await, Some(()));

        replace_workflow("plan", "new-model");
        first.state = "closed".into();
        tickets.send(vec![first, second]).unwrap();
        // Removal of the running ticket's workspace proves reconciliation continued.
        while first_cwd.exists() {
            sleep(Duration::from_millis(10)).await;
        }
        assert!(
            timeout(Duration::from_millis(150), wait_until_ready(&second_cwd))
                .await
                .is_err()
        );
        assert!(!second_cwd.exists());
        assert!(configurations.try_recv().is_err());

        replace_workflow("auto", "new-model");
        wait_until_ready(&second_cwd).await;
        assert_argv(&second_cwd, &["--mode", "auto", "--model", "new-model"]);
    })
    .await
    .unwrap();

    shutdown.send(true).unwrap();
    timeout(Duration::from_secs(3), task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn reports_partial_step_usage_and_terminal_totals() {
    for (scenario, expected) in [
        (
            "usage",
            vec![
                (Some(10), None, Some(12)),
                (Some(10), Some(2), Some(12)),
                (Some(14), Some(3), Some(17)),
                (Some(14), None, Some(17)),
            ],
        ),
        ("result_usage", vec![(None, Some(0), Some(25))]),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(dir.path(), scenario, 5_000);
        let (_stop, cancel) = watch::channel(false);
        let (events, mut receiver) = mpsc::unbounded_channel();
        let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
        let mut reported = Vec::new();
        while let Some(event) = receiver.recv().await {
            match event {
                SessionEvent::Metrics {
                    key: 7,
                    usage:
                        TokenUsage {
                            input_tokens,
                            output_tokens,
                            total_tokens,
                        },
                    rate_limits: None,
                } => reported.push((input_tokens, output_tokens, total_tokens)),
                SessionEvent::TurnCompleted { key: 7, reply } => {
                    reply.send(Ok(TurnDecision::Continue)).unwrap()
                }
                SessionEvent::Started { key: 7, .. } | SessionEvent::Activity { key: 7, .. } => {}
                _ => panic!("unexpected session event"),
            }
        }
        assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
        assert_eq!(reported, expected, "{scenario}");
    }
}

#[tokio::test]
async fn distinguishes_refusals_authentication_and_failed_results() {
    for (scenario, expected) in [
        (
            "denied",
            Outcome::Permanent("antigravity_permission_denied"),
        ),
        (
            "tool_denied",
            Outcome::Permanent("antigravity_permission_denied"),
        ),
        (
            "soft_deny",
            Outcome::Permanent("antigravity_permission_denied"),
        ),
        ("tool_error", Outcome::Transient("antigravity_tool_failed")),
        (
            "tool_quota_echo",
            Outcome::Transient("antigravity_tool_failed"),
        ),
        ("quota_agy_denied", Outcome::QuotaExhausted(None)),
        (
            "diagnostic_error",
            Outcome::Transient("antigravity_diagnostic_error"),
        ),
        (
            "auth",
            Outcome::Permanent("antigravity_authentication_required"),
        ),
        (
            "result_error",
            Outcome::Permanent("antigravity_waiting_for_input"),
        ),
        (
            "truncated",
            Outcome::Transient("antigravity_missing_result"),
        ),
        ("bad_exit", Outcome::Transient("antigravity_exit_failed")),
        (
            "transient_rate",
            Outcome::Transient("antigravity_result_failed"),
        ),
        ("quota_diagnostic", Outcome::QuotaExhausted(None)),
        (
            "auth_conflict",
            Outcome::Permanent("antigravity_authentication_required"),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(dir.path(), scenario, 5_000);
        let (_stop, cancel) = watch::channel(false);
        let (events, _receiver) = mpsc::unbounded_channel();
        assert_eq!(
            agent
                .run(run(dir.path()), cancel, events)
                .await
                .classification(),
            &expected,
            "{scenario}"
        );
    }
}

#[tokio::test]
async fn extracts_the_announced_quota_reset_from_the_failed_result() {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(dir.path(), "quota_result", 5_000);
    let (_stop, cancel) = watch::channel(false);
    let (events, _) = mpsc::unbounded_channel();
    let before = time::OffsetDateTime::now_utc();
    let outcome = agent.run(run(dir.path()), cancel, events).await;
    let Outcome::QuotaExhausted(Some(reset)) = outcome.classification() else {
        panic!("missing quota deadline: {outcome:?}");
    };
    let delay = time::Duration::seconds(3_723);
    assert!((before + delay..=time::OffsetDateTime::now_utc() + delay).contains(reset));
}

#[tokio::test]
async fn quota_survives_a_headless_refusal_in_the_same_turn() {
    for scenario in [
        "quota_soft_deny",
        "quota_result_denied",
        "quota_in_tool_denial",
        "quota_in_tool_denial_text",
        "quota_in_result_error_type",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(dir.path(), scenario, 5_000);
        let (_stop, cancel) = watch::channel(false);
        let (events, _) = mpsc::unbounded_channel();
        let before = time::OffsetDateTime::now_utc();
        let outcome = agent.run(run(dir.path()), cancel, events).await;
        let Outcome::QuotaExhausted(Some(reset)) = outcome.classification() else {
            panic!("{scenario}: missing quota deadline: {outcome:?}");
        };
        let delay = time::Duration::seconds(9_785);
        assert!(
            (before + delay..=time::OffsetDateTime::now_utc() + delay).contains(reset),
            "{scenario}"
        );
    }
}

#[tokio::test]
async fn successful_local_changes_are_handed_off_after_a_tracker_read_failure() {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(dir.path(), "success", 5_000);
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
    while let Some(event) = receiver.recv().await {
        if let SessionEvent::TurnCompleted { reply, .. } = event {
            reply
                .send(Err(Outcome::Transient("issue_refresh_failed")))
                .unwrap();
        }
    }
    assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
}

#[tokio::test]
async fn cancellation_and_timeout_stop_the_process_group() {
    for cancel_manually in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(
            dir.path(),
            "wait",
            if cancel_manually { 10_000 } else { 1_000 },
        );
        let (stop, cancel) = watch::channel(false);
        let (events, _receiver) = mpsc::unbounded_channel();
        let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
        let ready = dir.path().join("ready.txt");
        let worker: libc::pid_t = timeout(Duration::from_secs(3), async {
            loop {
                if let Ok(pid) = fs::read_to_string(&ready)
                    && let Ok(pid) = pid.trim().parse()
                {
                    break pid;
                }
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        if cancel_manually {
            stop.send(true).unwrap();
        }
        let expected = if cancel_manually {
            Outcome::Cancelled
        } else {
            Outcome::Transient("antigravity_turn_timeout")
        };
        assert_eq!(
            timeout(Duration::from_secs(8), session)
                .await
                .unwrap()
                .unwrap(),
            expected
        );
        assert!(dir.path().join("stopped.txt").exists());
        assert_ne!(unsafe { libc::kill(worker, 0) }, 0);
    }
}

#[tokio::test]
async fn extracts_normalized_activity_and_final_summary_from_stream_json() {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(dir.path(), "activity", 5_000);
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
    let mut steps = Vec::new();
    let mut summaries = Vec::new();
    while let Some(event) = receiver.recv().await {
        match event {
            SessionEvent::Activity {
                step, turn_summary, ..
            } => {
                if let Some(step) = step {
                    steps.push(step);
                }
                if let Some(summary) = turn_summary {
                    summaries.push(summary);
                }
            }
            SessionEvent::TurnCompleted { reply, .. } => {
                reply.send(Ok(TurnDecision::Continue)).unwrap()
            }
            _ => {}
        }
    }
    assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
    let serialized = serde_json::to_string(&steps).unwrap();
    assert!(!serialized.contains("ghp_1234567890abcdef"));
    assert!(!serialized.contains("RAW_STDOUT_LEAK"));
    assert!(!serialized.contains("/tmp/mlt-secret/rpc"));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Command
            && s.status == Some(ActivityStatus::Running)
            && s.summary == "cargo test --locked TOKEN=[REDACTED]"
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::File
            && s.status == Some(ActivityStatus::Completed)
            && s.summary == "src/orchestrator.rs"
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Tool
            && s.status == Some(ActivityStatus::Running)
            && s.summary == "github_publish"
    }));
    assert!(
        steps
            .iter()
            .any(|s| { s.kind == ActivityKind::Thinking && s.summary == "Vérification du diff" })
    );
    assert!(
        steps.iter().any(|s| {
            s.kind == ActivityKind::Thinking && s.summary == "Contrôle des cas limites"
        })
    );
    assert!(
        steps
            .iter()
            .any(|s| { s.kind == ActivityKind::Thinking && s.summary == "Analyse explicite" })
    );
    assert_eq!(summaries, vec!["Correctif appliqué et vérifié."]);

    let err_dir = tempfile::tempdir().unwrap();
    let err_agent = fake(err_dir.path(), "tool_denied", 5_000);
    let (_stop2, cancel2) = watch::channel(false);
    let (events2, mut receiver2) = mpsc::unbounded_channel();
    let err_session = tokio::spawn(err_agent.run(run(err_dir.path()), cancel2, events2));
    let mut err_steps = Vec::new();
    while let Some(event) = receiver2.recv().await {
        if let SessionEvent::Activity {
            step: Some(step), ..
        } = event
        {
            err_steps.push(step);
        }
    }
    assert_eq!(
        err_session.await.unwrap().classification(),
        &Outcome::Permanent("antigravity_permission_denied")
    );
    assert!(err_steps.iter().any(|s| {
        s.kind == ActivityKind::Tool
            && s.status == Some(ActivityStatus::Failed)
            && s.summary == "PERMISSION_DENIED"
    }));
}

#[tokio::test]
async fn assembles_interleaved_responses_and_reports_progress_before_the_result() {
    let activity = activity_events("stream_responses").await;
    let serialized = serde_json::to_string(&activity).unwrap();
    assert!(!serialized.contains("ghp_12"));
    assert!(!serialized.contains("34567890abcdef"));

    let assembled_prefix = format!("Préparation {} du correctif", ".".repeat(60));
    let progress = format!("{assembled_prefix} [REDACTED] en cours");
    let completed = format!("{progress} terminée.");
    let steps: Vec<_> = activity
        .iter()
        .filter_map(|(step, _)| step.as_ref())
        .map(|step| {
            assert_eq!(step.kind, ActivityKind::Message);
            assert_eq!(step.status, Some(ActivityStatus::Completed));
            step.summary.as_str()
        })
        .collect();
    assert_eq!(
        steps,
        [
            "Vérification croisée.",
            completed.as_str(),
            "Réponse en une ligne.",
            "Ancien message.",
            "Ancien assistant.",
            "Ancienne réponse.",
            "Ancien texte.",
            "Compte rendu final. Vérifications terminées.",
        ],
    );
    let summaries: Vec<_> = activity
        .iter()
        .filter_map(|(step, summary)| Some((step.is_some(), summary.as_deref()?)))
        .collect();
    assert_eq!(
        summaries,
        [
            (false, "Préparation"),
            (false, "Vérification"),
            (false, assembled_prefix.as_str()),
            (true, "Vérification croisée."),
            (false, progress.as_str()),
            (true, completed.as_str()),
            (true, "Réponse en une ligne."),
            (true, "Compte rendu final.\nVérifications terminées."),
        ],
    );
}

#[tokio::test]
async fn antigravity_stable_actions_collapse_and_a_repeated_result_is_not_a_second_message() {
    let activity = activity_events("transitions").await;
    let steps: Vec<_> = activity
        .iter()
        .filter_map(|(step, _)| step.clone())
        .collect();
    let rows: Vec<_> = fold_activity(steps)
        .into_iter()
        .map(|step| (step.kind, step.summary, step.status))
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                ActivityKind::Command,
                "cargo test".into(),
                Some(ActivityStatus::Completed)
            ),
            (
                ActivityKind::File,
                "src/lib.rs".into(),
                Some(ActivityStatus::Completed)
            ),
            (
                ActivityKind::Tool,
                "search_web".into(),
                Some(ActivityStatus::Failed)
            ),
            (
                ActivityKind::Message,
                "Réponse stable.".into(),
                Some(ActivityStatus::Completed)
            ),
        ]
    );
    assert_eq!(
        activity
            .iter()
            .filter(|(step, _)| step.is_some())
            .filter(|(step, _)| step.as_ref().unwrap().kind == ActivityKind::Message)
            .count(),
        1
    );
    assert!(
        activity
            .iter()
            .any(|(_, summary)| { summary.as_deref() == Some("Réponse stable.") })
    );
}

#[tokio::test]
async fn bounds_open_responses_and_the_retained_utf8_prefix() {
    let activity = activity_events("response_limits").await;
    let completed: Vec<_> = activity
        .iter()
        .filter_map(|(step, summary)| Some((step.as_ref()?.summary.as_str(), summary.as_deref()?)))
        .collect();
    assert_eq!(
        completed,
        [("Réponse 51", "Réponse 51"), ("Début", "Début")]
    );
    assert_eq!(
        activity.last().and_then(|(_, summary)| summary.as_deref()),
        Some("Début"),
    );
}

#[tokio::test]
async fn extracts_tool_names_parameters_and_safe_subagent_labels() {
    use ActivityKind::{Command, File, Tool};
    use ActivityStatus::{Completed, Running};

    let activity = activity_events("stream_tools").await;
    let steps: Vec<_> = activity
        .iter()
        .filter_map(|(step, _)| step.as_ref())
        .map(|step| (step.kind, step.status, step.summary.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            (Command, Some(Running), "run_command"),
            (
                Command,
                Some(Completed),
                "cargo test --locked TOKEN=[REDACTED]"
            ),
            (File, Some(Running), "view_file"),
            (File, Some(Completed), "src/lib.rs"),
            (Tool, Some(Running), "search_web"),
            (
                Tool,
                Some(Completed),
                "Délégation : explorer, Relecture Rust, [REDACTED]"
            ),
        ],
    );
}

#[tokio::test]
async fn returns_the_immediate_error_with_configured_values_redacted_before_truncation() {
    for (scenario, reason, expected) in [
        (
            "denied",
            Outcome::Permanent("antigravity_permission_denied"),
            "permission check failed for unsandboxed \"cargo test\"".into(),
        ),
        (
            "tool_denied",
            Outcome::Permanent("antigravity_permission_denied"),
            "Rejected by policy".into(),
        ),
        (
            "diagnostic_secret",
            Outcome::Permanent("antigravity_permission_denied"),
            "[REDACTED]".into(),
        ),
        (
            "tool_secret",
            Outcome::Permanent("antigravity_permission_denied"),
            format!("{} [RED…", "0".repeat(494)),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(dir.path(), scenario, 5_000);
        let (_stop, cancel) = watch::channel(false);
        let (events, _receiver) = mpsc::unbounded_channel();
        let mut run = run(dir.path());
        run.secrets = meloetta::agent::SecretRedactor::new(["opaque!credential@value".into()]);
        let (outcome, detail) = agent.run(run, cancel, events).await.into_parts();
        assert_eq!(outcome, reason, "{scenario}");
        assert_eq!(detail.unwrap().as_str(), expected, "{scenario}");
    }
}

#[tokio::test]
async fn antigravity_excludes_declared_notification_env_vars() {
    const TEST: &str = "antigravity_excludes_declared_notification_env_vars";
    if std::env::var_os("MELOETTA_AGY_NTFY_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_AGY_NTFY_TEST_CHILD", "1")
            .env("MELOETTA_NTFY_URL", "https://ntfy.example/secret-topic")
            .env("MELOETTA_NTFY_TOKEN", "tk_secret_agy_token")
            .env("SSL_CERT_FILE", "/tmp/secret-cert-as-ntfy")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let executable = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/check_notification_env.sh");
    let dir = tempfile::tempdir().unwrap();
    let agent = Antigravity::new(
        &AntigravitySettings {
            executable,
            ..Default::default()
        },
        "LANG",
    )
    .unwrap()
    .with_removed_envs([
        "MELOETTA_NTFY_URL".into(),
        "MELOETTA_NTFY_TOKEN".into(),
        "SSL_CERT_FILE".into(),
    ]);
    let (_stop, cancel) = watch::channel(false);
    let (events, _receiver) = mpsc::unbounded_channel();
    let run = run(dir.path());
    let cwd = run.cwd.clone();
    let _ = agent.run(run, cancel, events).await;
    assert_eq!(
        fs::read_to_string(cwd.join("notification_env.txt")).unwrap(),
        "||"
    );
}
