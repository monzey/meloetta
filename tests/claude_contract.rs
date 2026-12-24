use meloetta::{
    adapters::claude::Claude,
    agent::{
        ActivityKind, ActivityStatus, ActivityStep, Agent, Outcome, Run, SessionEvent, TokenUsage,
        TurnDecision,
    },
    dashboard::fold_activity,
    tracker::Ticket,
    workflow::{AgentKind, ClaudeSettings},
};
use std::{fs, path::PathBuf, process::Command, time::Duration};
use time::OffsetDateTime;
use tokio::{
    sync::{mpsc, watch},
    time::{sleep, timeout},
};

fn fixture(scenario: &str, turn_timeout_ms: u64) -> (tempfile::TempDir, Claude, Run) {
    fixture_with_effort(scenario, turn_timeout_ms, None)
}

fn fixture_with_effort(
    scenario: &str,
    turn_timeout_ms: u64,
    effort: Option<&str>,
) -> (tempfile::TempDir, Claude, Run) {
    // Execute the immutable, executable fixture in place to avoid concurrent writers (ETXTBSY).
    let executable =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_claude.sh");
    let cwd = tempfile::tempdir().unwrap();
    fs::write(cwd.path().join("scenario.txt"), scenario).unwrap();
    let agent = Claude::new(
        &ClaudeSettings {
            executable,
            turn_timeout_ms,
            model: Some("sonnet".into()),
            reasoning_effort: effort.map(str::to_owned),
            permission_mode: Some("dontAsk".into()),
            ..Default::default()
        },
        "LANG",
    )
    .unwrap();
    let run = Run {
        prepared: Default::default(),
        review_target: None,
        key: 7,
        agent_kind: AgentKind::Claude,
        ticket: Ticket::default(),
        cwd: cwd.path().canonicalize().unwrap(),
        prompt: "GH-73\nVérifier la copie.\n".into(),
        max_turns: 20,
        secrets: Default::default(),
    };
    (cwd, agent, run)
}

async fn attempt(agent: Claude, run: Run) -> (Outcome, Vec<SessionEvent>) {
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let task = tokio::spawn(agent.run(run, cancel, events));
    timeout(Duration::from_secs(8), async {
        let mut received = Vec::new();
        while let Some(event) = receiver.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                reply.send(Ok(TurnDecision::Continue)).unwrap();
            } else {
                received.push(event);
            }
        }
        (task.await.unwrap(), received)
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn launches_in_the_copy_without_service_secrets_and_reports_activity_and_usage() {
    const TEST: &str =
        "launches_in_the_copy_without_service_secrets_and_reports_activity_and_usage";
    if std::env::var_os("MELOETTA_CLAUDE_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_CLAUDE_TEST_CHILD", "1")
            .env("LANG", "custom-tracker-secret")
            .env("MELOETTA_GITHUB_TOKEN", "test-token")
            .env("MELOETTA_GITHUB_PUBLISH_TOKEN", "test-token")
            .env("MELOETTA_NOTIFY_TOKEN", "test-token")
            .env("GH_TOKEN", "test-token")
            .env("GITHUB_TOKEN", "test-token")
            .env("ANTHROPIC_API_KEY", "claude-test-key")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let (_dir, agent, run) = fixture_with_effort("success", 5_000, Some("medium"));
    let cwd = run.cwd.clone();
    let prompt = run.prompt.clone();
    let (outcome, events) = attempt(agent, run).await;
    assert_eq!(outcome, Outcome::LocalHandoff);
    assert_eq!(
        fs::read_to_string(cwd.join("cwd.txt")).unwrap().trim(),
        cwd.to_str().unwrap()
    );
    assert_eq!(fs::read_to_string(cwd.join("prompt.txt")).unwrap(), prompt);
    assert_eq!(
        fs::read_to_string(cwd.join("options.txt")).unwrap(),
        "--model\nsonnet\n--effort\nmedium\n--permission-mode\ndontAsk\n"
    );
    assert!(
        fs::read_to_string(cwd.join("locale.txt"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fs::read_to_string(cwd.join("auth.txt")).unwrap(),
        "claude-test-key"
    );
    assert!(
        matches!(events[0], SessionEvent::Started { key: 7, ref session_id } if session_id == "claude-test")
    );
    let steps = events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::Activity {
                step: Some(step), ..
            } => Some(step),
            _ => None,
        })
        .collect::<Vec<_>>();
    for kind in [
        ActivityKind::Command,
        ActivityKind::File,
        ActivityKind::Tool,
        ActivityKind::Message,
        ActivityKind::Thinking,
    ] {
        assert!(steps.iter().any(|step| step.kind == kind), "{kind:?}");
    }
    assert!(steps.iter().any(|step| step.summary == "src/main.rs"));
    assert!(steps.iter().any(|step| {
        step.kind == ActivityKind::Thinking
            && step.summary == "Réflexion"
            && step.status == Some(ActivityStatus::Running)
    }));
    assert!(steps.iter().any(|step| {
        step.kind == ActivityKind::Message
            && step.summary == "Tâche terminée."
            && step.status == Some(ActivityStatus::Completed)
    }));
    assert!(steps.iter().any(|step| {
        step.summary == "cargo test" && step.status == Some(ActivityStatus::Running)
    }));
    assert!(
        steps
            .iter()
            .any(|step| step.summary == "cargo test"
                && step.status == Some(ActivityStatus::Completed))
    );
    assert!(events.iter().any(|event| matches!(event, SessionEvent::Activity { turn_summary: Some(summary), .. } if summary == "Travail terminé. [REDACTED]")));
    assert!(events.iter().any(
        |event| matches!(event, SessionEvent::Metrics { usage, .. } if *usage == TokenUsage {
            input_tokens: Some(20), output_tokens: Some(5), total_tokens: Some(25),
        })
    ));
    assert!(events.iter().any(|event| matches!(event, SessionEvent::ReportedDuration { key: 7, duration } if *duration == Duration::from_millis(42))));
}

#[tokio::test]
async fn claude_status_transitions_collapse_and_a_repeated_result_is_not_a_second_message() {
    let (dir, agent, run) = fixture("transitions", 5_000);
    let (outcome, events) = attempt(agent, run).await;
    assert_eq!(outcome, Outcome::LocalHandoff);
    assert_eq!(
        fs::read_to_string(dir.path().join("options.txt")).unwrap(),
        "--model\nsonnet\n--permission-mode\ndontAsk\n"
    );
    let steps = events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::Activity {
                step: Some(step), ..
            } => Some(step.clone()),
            _ => None,
        })
        .collect::<Vec<ActivityStep>>();
    let summaries = events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::Activity {
                turn_summary: Some(summary),
                ..
            } => Some(summary.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let rows: Vec<_> = fold_activity(steps)
        .into_iter()
        .map(|step| (step.kind, step.summary, step.status))
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                ActivityKind::Thinking,
                "Réflexion".into(),
                Some(ActivityStatus::Running)
            ),
            (
                ActivityKind::Message,
                "Bilan.".into(),
                Some(ActivityStatus::Completed)
            ),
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
                "WebSearch".into(),
                Some(ActivityStatus::Failed)
            ),
        ]
    );
    assert_eq!(summaries, ["Bilan."]);
}

#[tokio::test]
async fn maps_blockages_and_only_exposes_sanitized_details() {
    for (scenario, reason) in [
        ("auth", "claude_authentication_required"),
        ("permission", "claude_permission_denied"),
    ] {
        let (_dir, agent, run) = fixture(scenario, 5_000);
        let (outcome, events) = attempt(agent, run).await;
        let (outcome, detail) = outcome.into_parts();
        let detail = detail.unwrap();
        assert_eq!(outcome, Outcome::Permanent(reason));
        let summaries = events
            .iter()
            .filter_map(|event| match event {
                SessionEvent::Activity {
                    turn_summary: Some(summary),
                    ..
                } => Some(summary.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(summaries.contains(&detail.as_str()));
        assert!(detail.as_str().contains("[REDACTED]"));
        assert!(summaries.iter().all(
            |summary| !summary.contains("example-secret") && !summary.contains("secret-value")
        ));
    }
}

#[tokio::test]
async fn classifies_quota_and_invalid_completion() {
    for (scenario, expected) in [
        (
            "quota",
            Outcome::QuotaExhausted(Some(
                OffsetDateTime::from_unix_timestamp(2_147_483_647).unwrap(),
            )),
        ),
        ("quota_status", Outcome::QuotaExhausted(None)),
        (
            "expired_login",
            Outcome::Permanent("claude_authentication_required"),
        ),
        ("service_timeout", Outcome::Transient("claude_turn_timeout")),
        (
            "missing_result",
            Outcome::Transient("claude_missing_result"),
        ),
        (
            "success_exit_failed",
            Outcome::Transient("claude_exit_failed"),
        ),
        ("malformed", Outcome::Permanent("claude_invalid_json")),
        ("stalled", Outcome::Transient("claude_turn_timeout")),
    ] {
        let (_dir, agent, run) = fixture(scenario, if scenario == "stalled" { 300 } else { 5_000 });
        assert_eq!(
            attempt(agent, run).await.0.classification(),
            &expected,
            "{scenario}"
        );
    }
}

#[tokio::test]
async fn cancellation_reaps_the_cli_process() {
    let (dir, agent, run) = fixture("stalled", 60_000);
    let (stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let task = tokio::spawn(agent.run(run, cancel, events));
    timeout(Duration::from_secs(5), async {
        assert!(matches!(
            receiver.recv().await,
            Some(SessionEvent::Started { .. })
        ));
        let pid = loop {
            if let Ok(pid) = fs::read_to_string(dir.path().join("child.txt"))
                && let Ok(pid) = pid.trim().parse::<libc::pid_t>()
            {
                break pid;
            }
            sleep(Duration::from_millis(10)).await;
        };
        stop.send(true).unwrap();
        assert_eq!(task.await.unwrap(), Outcome::Cancelled);
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ESRCH)
        );
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn uses_the_same_sanitized_detail_for_activity_and_the_outcome() {
    for (scenario, expected) in [
        ("secret_result", "[REDACTED]".into()),
        ("secret_stderr", format!("{} [RED…", "0".repeat(494))),
    ] {
        let (_dir, agent, mut run) = fixture(scenario, 5_000);
        run.secrets = meloetta::agent::SecretRedactor::new(["opaque!credential@value".into()]);
        let (outcome, events) = attempt(agent, run).await;
        assert!(matches!(outcome.classification(), Outcome::Transient(_)));
        let (_, detail) = outcome.into_parts();
        assert_eq!(detail.unwrap().as_str(), expected);
        assert!(events.into_iter().any(|event| matches!(event,
            SessionEvent::Activity { turn_summary: Some(summary), .. } if summary == expected
        )));
    }
}

#[tokio::test]
async fn claude_excludes_declared_notification_env_vars() {
    const TEST: &str = "claude_excludes_declared_notification_env_vars";
    if std::env::var_os("MELOETTA_CLAUDE_NTFY_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_CLAUDE_NTFY_TEST_CHILD", "1")
            .env("MELOETTA_NTFY_URL", "https://ntfy.example/secret-topic")
            .env("MELOETTA_NTFY_TOKEN", "tk_secret_claude_token")
            .env("SSL_CERT_FILE", "/tmp/secret-cert-as-ntfy")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let executable =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/check_notification_env.sh");
    let cwd = tempfile::tempdir().unwrap();
    let canonical = cwd.path().canonicalize().unwrap();
    let agent = Claude::new(
        &ClaudeSettings {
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
    let run = Run {
        prepared: Default::default(),
        review_target: None,
        key: 7,
        agent_kind: AgentKind::Claude,
        ticket: Ticket::default(),
        cwd: canonical.clone(),
        prompt: "GH-50\n".into(),
        max_turns: 1,
        secrets: Default::default(),
    };
    let _ = attempt(agent, run).await;
    assert_eq!(
        fs::read_to_string(canonical.join("notification_env.txt")).unwrap(),
        "||"
    );
}
