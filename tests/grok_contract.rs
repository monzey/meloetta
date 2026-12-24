use meloetta::{
    adapters::grok::Grok,
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, Outcome, Run, SessionEvent, TokenUsage,
        TurnDecision,
    },
    dashboard::fold_activity,
    tracker::Ticket,
    workflow::{AgentKind, GrokSettings, Workflow},
};
use std::{fs, os::unix::fs::symlink, path::Path, process::Command, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    time::{sleep, timeout},
};

fn fake(directory: &Path, scenario: &str, settings: GrokSettings) -> Grok {
    let executable = directory.join("fake grok");
    symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_grok.sh"),
        &executable,
    )
    .unwrap();
    fs::write(directory.join("scenario.txt"), scenario).unwrap();
    Grok::new(
        &GrokSettings {
            executable,
            ..settings
        },
        "LANG",
    )
    .unwrap()
}

fn run(cwd: &Path) -> Run {
    let ticket = Ticket {
        identifier: "GH-43".into(),
        description: Some("first line\nsecond line ‘é’".into()),
        ..Ticket::default()
    };
    let workflow = Workflow::parse(
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $LANG\n  required_labels: [test]\nworkspace:\n  source: .\n  root: copies\n---\n{{ issue.identifier }}\n{{ issue.description }}",
    )
    .unwrap();
    Run {
        prepared: Default::default(),
        review_target: None,
        agent_kind: AgentKind::Grok,
        key: 9,
        prompt: workflow.render(&ticket, None).unwrap(),
        ticket,
        cwd: cwd.canonicalize().unwrap(),
        max_turns: 20,
        secrets: Default::default(),
    }
}

#[tokio::test]
async fn delivers_prompt_file_outside_copy_without_github_secrets_and_cleans_up() {
    if std::env::var_os("MELOETTA_GROK_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "delivers_prompt_file_outside_copy_without_github_secrets_and_cleans_up",
            ])
            .env("MELOETTA_GROK_TEST_CHILD", "1")
            .env("LANG", "custom-tracker-secret")
            .env("MELOETTA_GITHUB_TOKEN", "test-token")
            .env("MELOETTA_GITHUB_PUBLISH_TOKEN", "test-token")
            .env("GH_TOKEN", "test-token")
            .env("GITHUB_TOKEN", "test-token")
            .env("XAI_API_KEY", "xai-local-test-key")
            .env("GROK_HOME", "/tmp/grok-home-test")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(
        dir.path(),
        "success",
        GrokSettings {
            turn_timeout_ms: 5_000,
            model: Some("grok-4".into()),
            reasoning_effort: Some("medium".into()),
            permission_mode: Some("bypassPermissions".into()),
            sandbox: Some("disabled".into()),
            ..Default::default()
        },
    );
    let run = run(dir.path());
    let cwd = run.cwd.clone();
    let prompt = run.prompt.clone();
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(run, cancel, events));
    assert!(
        matches!(receiver.recv().await, Some(SessionEvent::Started { key: 9, session_id }) if session_id == "grok-test-1")
    );
    let mut activity = 0;
    while let Some(event) = receiver.recv().await {
        match event {
            SessionEvent::Activity { key: 9, .. } => activity += 1,
            SessionEvent::TurnCompleted { key: 9, reply } => {
                reply.send(Ok(TurnDecision::Continue)).unwrap()
            }
            _ => panic!("unexpected session event"),
        }
    }
    assert!(activity >= 3);
    assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
    assert_eq!(
        fs::read_to_string(cwd.join("cwd.txt")).unwrap().trim(),
        cwd.to_str().unwrap()
    );
    assert_eq!(fs::read_to_string(cwd.join("prompt.txt")).unwrap(), prompt);
    assert_eq!(
        fs::read_to_string(cwd.join("prompt_mode.txt"))
            .unwrap()
            .trim(),
        "600"
    );
    let prompt_path = fs::read_to_string(cwd.join("prompt_path.txt")).unwrap();
    assert!(!Path::new(prompt_path.trim()).exists());
    assert_eq!(
        fs::read_to_string(cwd.join("effort.txt")).unwrap(),
        "medium"
    );
    assert_eq!(
        fs::read_to_string(cwd.join("options.txt")).unwrap(),
        "grok-4\nbypassPermissions\ndisabled\n"
    );
    assert_eq!(
        fs::read_to_string(cwd.join("grok_env.txt")).unwrap(),
        "xai-local-test-key\n/tmp/grok-home-test\n"
    );
    assert_eq!(
        fs::read_to_string(cwd.join("changes.txt")).unwrap(),
        "worked"
    );
}

#[tokio::test]
async fn reports_intermediate_and_terminal_token_usage() {
    for (scenario, expected) in [
        (
            "usage",
            vec![
                (Some(10), Some(2), Some(12)),
                (Some(100), Some(7), Some(107)),
            ],
        ),
        ("result_usage", vec![(None, Some(0), Some(25))]),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(
            dir.path(),
            scenario,
            GrokSettings {
                turn_timeout_ms: 5_000,
                ..Default::default()
            },
        );
        let (_stop, cancel) = watch::channel(false);
        let (events, mut receiver) = mpsc::unbounded_channel();
        let session = tokio::spawn(agent.run(run(dir.path()), cancel, events));
        let mut reported = Vec::new();
        while let Some(event) = receiver.recv().await {
            match event {
                SessionEvent::Metrics {
                    key: 9,
                    usage:
                        TokenUsage {
                            input_tokens,
                            output_tokens,
                            total_tokens,
                        },
                    rate_limits: None,
                } => reported.push((input_tokens, output_tokens, total_tokens)),
                SessionEvent::TurnCompleted { key: 9, reply } => {
                    reply.send(Ok(TurnDecision::Continue)).unwrap()
                }
                SessionEvent::Started { key: 9, .. } | SessionEvent::Activity { key: 9, .. } => {}
                _ => panic!("unexpected session event"),
            }
        }
        assert_eq!(session.await.unwrap(), Outcome::LocalHandoff);
        assert!(!dir.path().join("effort.txt").exists());
        assert_eq!(reported, expected, "{scenario}");
    }
}

#[tokio::test]
async fn distinguishes_auth_permission_quota_and_runtime_failures() {
    for (scenario, expected) in [
        ("auth", Outcome::Permanent("grok_authentication_required")),
        ("denied", Outcome::Permanent("grok_permission_denied")),
        ("tool_denied", Outcome::Permanent("grok_permission_denied")),
        (
            "diagnostic_error",
            Outcome::Transient("grok_diagnostic_error"),
        ),
        ("result_error", Outcome::Transient("grok_result_failed")),
        ("truncated", Outcome::Transient("grok_missing_result")),
        ("bad_exit", Outcome::Transient("grok_exit_failed")),
        ("invalid_json", Outcome::Permanent("grok_invalid_json")),
        ("quota_diagnostic", Outcome::QuotaExhausted(None)),
        (
            "auth_conflict",
            Outcome::Permanent("grok_authentication_required"),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(
            dir.path(),
            scenario,
            GrokSettings {
                turn_timeout_ms: 5_000,
                ..Default::default()
            },
        );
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
async fn extracts_relative_and_rfc3339_quota_resets() {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(
        dir.path(),
        "quota_relative",
        GrokSettings {
            turn_timeout_ms: 5_000,
            ..Default::default()
        },
    );
    let (_stop, cancel) = watch::channel(false);
    let (events, _) = mpsc::unbounded_channel();
    let before = time::OffsetDateTime::now_utc();
    let outcome = agent.run(run(dir.path()), cancel, events).await;
    let Outcome::QuotaExhausted(Some(reset)) = outcome.classification() else {
        panic!("missing relative quota deadline: {outcome:?}");
    };
    let delay = time::Duration::seconds(3_723);
    assert!((before + delay..=time::OffsetDateTime::now_utc() + delay).contains(reset));

    let dir = tempfile::tempdir().unwrap();
    let agent = fake(
        dir.path(),
        "quota_rfc3339",
        GrokSettings {
            turn_timeout_ms: 5_000,
            ..Default::default()
        },
    );
    let (_stop, cancel) = watch::channel(false);
    let (events, _) = mpsc::unbounded_channel();
    let outcome = agent.run(run(dir.path()), cancel, events).await;
    let expected = time::OffsetDateTime::parse(
        "2030-01-02T03:04:05Z",
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    assert_eq!(
        outcome.classification(),
        &Outcome::QuotaExhausted(Some(expected))
    );
}

#[tokio::test]
async fn successful_local_changes_are_handed_off_after_a_tracker_read_failure() {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(
        dir.path(),
        "success",
        GrokSettings {
            turn_timeout_ms: 5_000,
            ..Default::default()
        },
    );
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
async fn cancellation_and_timeout_stop_the_process_group_and_remove_prompt_file() {
    for cancel_manually in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(
            dir.path(),
            "wait",
            GrokSettings {
                turn_timeout_ms: if cancel_manually { 10_000 } else { 1_000 },
                ..Default::default()
            },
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
            Outcome::Transient("grok_turn_timeout")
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
        let prompt_path = fs::read_to_string(dir.path().join("prompt_path.txt")).unwrap();
        assert!(!Path::new(prompt_path.trim()).exists());
    }
}

#[tokio::test]
async fn extracts_normalized_activity_and_final_summary_from_grok_stream() {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(
        dir.path(),
        "activity",
        GrokSettings {
            turn_timeout_ms: 5_000,
            ..Default::default()
        },
    );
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
    assert!(!serialized.contains("xai-secret123456"));
    assert!(!serialized.contains("/tmp/mlt-secret/rpc"));
    assert!(
        steps
            .iter()
            .any(|s| { s.kind == ActivityKind::Thinking && s.summary == "Checking repo" })
    );
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Command
            && s.status == Some(ActivityStatus::Running)
            && s.summary == "cargo test --locked XAI_API_KEY=[REDACTED]"
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::File
            && s.status == Some(ActivityStatus::Completed)
            && s.summary == "src/dashboard.rs"
    }));
    assert!(
        steps
            .iter()
            .any(|s| { s.kind == ActivityKind::Tool && s.summary == "github_handoff" })
    );
    let messages: Vec<_> = steps
        .iter()
        .filter(|step| step.kind == ActivityKind::Message)
        .map(|step| step.summary.as_str())
        .collect();
    assert_eq!(messages, ["Modifications terminées"]);
    assert_eq!(summaries, vec!["Modifications terminées"]);
}

async fn activity_of(scenario: &str) -> (Vec<ActivityStep>, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let agent = fake(
        dir.path(),
        scenario,
        GrokSettings {
            turn_timeout_ms: 5_000,
            ..Default::default()
        },
    );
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
    (steps, summaries)
}

#[tokio::test]
async fn grok_thinking_deltas_collapse_and_the_turn_summary_keeps_the_last_assistant_message() {
    let (steps, summaries) = activity_of("thinking_stream").await;
    assert!(steps.iter().all(|step| step.summary != "Réflexion"));
    let timeline = fold_activity(steps);
    let thinking: Vec<_> = timeline
        .iter()
        .filter(|step| step.kind == ActivityKind::Thinking)
        .map(|step| (step.summary.as_str(), step.status))
        .collect();
    assert_eq!(thinking.len(), 3);
    assert_eq!(
        thinking[0],
        ("Checking repo", Some(ActivityStatus::Completed))
    );
    assert_eq!(thinking[1].0.chars().count(), 200);
    assert!(thinking[1].0.ends_with('…'));
    assert!(thinking[1].0.chars().all(|c| c == 'é' || c == '…'));
    assert_eq!(thinking[1].1, Some(ActivityStatus::Completed));
    assert_eq!(
        thinking[2],
        ("Suite du raisonnement", Some(ActivityStatus::Completed))
    );
    let messages: Vec<_> = timeline
        .iter()
        .filter(|step| step.kind == ActivityKind::Message)
        .map(|step| step.summary.as_str())
        .collect();
    assert_eq!(messages, ["Première phrase.", "Deuxième phrase."]);
    assert_eq!(summaries, vec!["Deuxième phrase."]);
    assert!(
        !summaries
            .iter()
            .any(|summary| summary.contains("Première phrase.Deuxième"))
    );
}

#[tokio::test]
async fn grok_running_actions_occupy_one_timeline_row_and_result_text_is_the_fallback() {
    let (steps, summaries) = activity_of("transitions").await;
    let timeline = fold_activity(steps);
    let rows: Vec<_> = timeline
        .iter()
        .filter(|step| step.kind != ActivityKind::Thinking)
        .map(|step| (step.kind, step.summary.as_str(), step.status))
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                ActivityKind::Command,
                "cargo test",
                Some(ActivityStatus::Completed)
            ),
            (
                ActivityKind::File,
                "src/lib.rs",
                Some(ActivityStatus::Completed)
            ),
            (ActivityKind::Tool, "search", Some(ActivityStatus::Failed)),
            (
                ActivityKind::Message,
                "Seul.",
                Some(ActivityStatus::Completed)
            ),
        ]
    );
    assert_eq!(summaries, vec!["Seul."]);
}

#[tokio::test]
async fn returns_the_immediate_error_with_configured_values_redacted_before_truncation() {
    for (scenario, reason, expected) in [
        (
            "result_secret",
            Outcome::Transient("grok_result_failed"),
            "[REDACTED]".into(),
        ),
        (
            "diagnostic_secret",
            Outcome::Transient("grok_diagnostic_error"),
            format!("Error: {} [RED…", "0".repeat(487)),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let agent = fake(dir.path(), scenario, GrokSettings::default());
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
async fn grok_excludes_declared_notification_env_vars() {
    const TEST: &str = "grok_excludes_declared_notification_env_vars";
    if std::env::var_os("MELOETTA_GROK_NTFY_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_GROK_NTFY_TEST_CHILD", "1")
            .env("MELOETTA_NTFY_URL", "https://ntfy.example/secret-topic")
            .env("MELOETTA_NTFY_TOKEN", "tk_secret_grok_token")
            .env("SSL_CERT_FILE", "/tmp/secret-cert-as-ntfy")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let executable = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/check_notification_env.sh");
    let dir = tempfile::tempdir().unwrap();
    let agent = Grok::new(
        &GrokSettings {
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
