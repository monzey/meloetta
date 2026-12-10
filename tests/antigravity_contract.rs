use meloetta::{
    adapters::antigravity::Antigravity,
    agent::{Agent, Outcome, Run, SessionEvent, TokenUsage},
    tracker::Ticket,
    workflow::{AntigravitySettings, Workflow},
};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    time::{sleep, timeout},
};

fn fake(directory: &Path, scenario: &str, turn_timeout_ms: u64) -> Antigravity {
    let executable = directory.join("fake agy");
    fs::write(&executable, include_str!("fixtures/fake_antigravity.sh")).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(directory.join("scenario.txt"), scenario).unwrap();
    Antigravity::new(
        &AntigravitySettings {
            executable,
            turn_timeout_ms,
            ..Default::default()
        },
        "LANG",
    )
    .unwrap()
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
        agent_kind: meloetta::workflow::AgentKind::Antigravity,
        key: 7,
        prompt: workflow.render(&ticket, None).unwrap(),
        ticket,
        cwd: cwd.canonicalize().unwrap(),
        max_turns: 20,
    }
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
            SessionEvent::Activity { key: 7 } => activity += 1,
            SessionEvent::TurnCompleted { key: 7, reply } => reply.send(Ok(())).unwrap(),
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
                SessionEvent::TurnCompleted { key: 7, reply } => reply.send(Ok(())).unwrap(),
                SessionEvent::Started { key: 7, .. } | SessionEvent::Activity { key: 7 } => {}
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
            agent.run(run(dir.path()), cancel, events).await,
            expected,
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
    let Outcome::QuotaExhausted(Some(reset)) = outcome else {
        panic!("missing quota deadline: {outcome:?}");
    };
    let delay = time::Duration::seconds(3_723);
    assert!((before + delay..=time::OffsetDateTime::now_utc() + delay).contains(&reset));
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
