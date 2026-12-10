use meloetta::{
    adapters::codex::Codex,
    agent::{ActivityKind, ActivityStatus, Agent, Outcome, Run, SessionEvent, TokenUsage},
    workflow::CodexSettings,
};
use serde_json::json;
use tokio::sync::{mpsc, watch};

#[tokio::test]
async fn launches_protocol_in_workspace_rejects_approval_and_reports_metrics() {
    let dir = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let settings = CodexSettings {
        command: format!("bash '{script}' metrics"),
        ..CodexSettings::default()
    };
    let agent = Codex::new(settings, "MELOETTA_TEST_SECRET".into());
    let (_stop, receiver) = watch::channel(false);
    let (events, mut received) = mpsc::unbounded_channel();
    let cwd = dir.path().canonicalize().unwrap();
    let attempt = agent.run(
        Run {
            agent_kind: meloetta::workflow::AgentKind::Codex,
            key: 4,
            ticket: Default::default(),
            cwd: cwd.clone(),
            prompt: "fixture prompt".into(),
            max_turns: 1,
        },
        receiver,
        events,
    );
    let (result, ()) = tokio::join!(attempt, async {
        for _ in 0..2 {
            assert!(matches!(
                received.recv().await,
                Some(SessionEvent::Activity { key: 4, .. })
            ));
        }
        let total = TokenUsage {
            input_tokens: Some(12),
            output_tokens: Some(3),
            total_tokens: Some(15),
        };
        assert!(matches!(
            received.recv().await,
            Some(SessionEvent::Metrics { key: 4, usage, rate_limits: None }) if usage == total
        ));
        assert!(matches!(
            received.recv().await,
            Some(SessionEvent::Activity { key: 4, .. })
        ));
        assert!(
            matches!(received.recv().await, Some(SessionEvent::Started { key: 4, session_id })
        if session_id == "fixture-thread-fixture-turn")
        );
        assert!(matches!(
            received.recv().await,
            Some(SessionEvent::Activity { key: 4, .. })
        ));
        for (expected_usage, expected_limits) in [
            (total, Some(json!({"primary":{"used_percent":10}}))),
            (
                TokenUsage::default(),
                Some(json!({"primary":{"usedPercent":20}})),
            ),
            (
                TokenUsage {
                    input_tokens: Some(15),
                    ..TokenUsage::default()
                },
                None,
            ),
        ] {
            let Some(SessionEvent::Metrics {
                key: 4,
                usage,
                rate_limits,
            }) = received.recv().await
            else {
                panic!("missing metrics");
            };
            assert_eq!(usage, expected_usage);
            assert_eq!(rate_limits.map(serde_json::Value::Object), expected_limits);
        }
        for _ in 0..5 {
            assert!(matches!(
                received.recv().await,
                Some(SessionEvent::Activity { key: 4, .. })
            ));
        }
        let Some(SessionEvent::TurnCompleted { key: 4, reply }) = received.recv().await else {
            panic!("missing tracker refresh request");
        };
        reply.send(Ok(())).unwrap();
    });
    assert_eq!(result, Outcome::Completed);
    assert_eq!(
        std::fs::read_to_string(cwd.join("fixture-working-directory"))
            .unwrap()
            .trim(),
        cwd.to_str().unwrap()
    );
}

#[tokio::test]
async fn returns_transient_timeout_and_terminates_process() {
    let dir = tempfile::tempdir().unwrap();
    let settings = CodexSettings {
        command: "exec sleep 600".into(),
        read_timeout_ms: 50,
        ..CodexSettings::default()
    };
    let agent = Codex::new(settings, "MELOETTA_TEST_SECRET".into());
    let (_stop, receiver) = watch::channel(false);
    let (events, _) = mpsc::unbounded_channel();
    let result = agent
        .run(
            Run {
                agent_kind: meloetta::workflow::AgentKind::Codex,
                key: 1,
                ticket: Default::default(),
                cwd: dir.path().canonicalize().unwrap(),
                prompt: String::new(),
                max_turns: 1,
            },
            receiver,
            events,
        )
        .await;
    assert_eq!(result, Outcome::Transient("agent_request_timeout"));
}

#[tokio::test]
async fn reports_explicit_account_quota_only() {
    let dir = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    for (scenario, expected) in [
        (
            "usageLimitExceeded",
            Outcome::QuotaExhausted(Some(
                time::OffsetDateTime::from_unix_timestamp(4_000_000_000).unwrap(),
            )),
        ),
        ("request_quota", Outcome::QuotaExhausted(None)),
        ("unauthorized", Outcome::Permanent("agent_turn_failed")),
        (
            "rateLimitExceeded",
            Outcome::Transient("agent_temporarily_unavailable"),
        ),
        (
            "serverOverloaded",
            Outcome::Transient("agent_temporarily_unavailable"),
        ),
    ] {
        let agent = Codex::new(
            CodexSettings {
                command: format!("bash '{script}' {scenario}"),
                ..CodexSettings::default()
            },
            "MELOETTA_TEST_SECRET".into(),
        );
        let (_stop, cancel) = watch::channel(false);
        let (events, _) = mpsc::unbounded_channel();
        let result = agent
            .run(
                Run {
                    agent_kind: meloetta::workflow::AgentKind::Codex,
                    key: 1,
                    ticket: Default::default(),
                    cwd: dir.path().canonicalize().unwrap(),
                    prompt: "fixture prompt".into(),
                    max_turns: 1,
                },
                cancel,
                events,
            )
            .await;
        assert_eq!(result, expected, "{scenario}");
    }
}

#[tokio::test]
async fn extracts_normalized_activity_and_turn_summary_without_leaking_raw_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let agent = Codex::new(
        CodexSettings {
            command: format!("bash '{script}' activity"),
            ..CodexSettings::default()
        },
        "MELOETTA_TEST_SECRET".into(),
    );
    let (_stop, receiver) = watch::channel(false);
    let (events, mut received) = mpsc::unbounded_channel();
    let cwd = dir.path().canonicalize().unwrap();
    let attempt = agent.run(
        Run {
            agent_kind: meloetta::workflow::AgentKind::Codex,
            key: 11,
            ticket: Default::default(),
            cwd,
            prompt: "fixture prompt".into(),
            max_turns: 1,
        },
        receiver,
        events,
    );
    let (result, (steps, summaries)) = tokio::join!(attempt, async {
        let mut steps = Vec::new();
        let mut summaries = Vec::new();
        while let Some(event) = received.recv().await {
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
                SessionEvent::TurnCompleted { reply, .. } => reply.send(Ok(())).unwrap(),
                _ => {}
            }
        }
        (steps, summaries)
    });
    assert_eq!(result, Outcome::Completed);
    let serialized = serde_json::to_string(&steps).unwrap();
    assert!(!serialized.contains("ghp_1234567890abcdef"));
    assert!(!serialized.contains("RAW_COMMAND_OUTPUT_DO_NOT_EXPOSE"));
    assert!(!serialized.contains("RAW_DIFF_DO_NOT_EXPOSE"));
    assert!(!serialized.contains("RAW_TOOL_ARG"));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Command
            && s.status == Some(ActivityStatus::Running)
            && s.summary.contains("MELOETTA_TOKEN=[REDACTED]")
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Command
            && s.status == Some(ActivityStatus::Completed)
            && s.summary == "cargo test --locked"
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::File
            && s.status == Some(ActivityStatus::Completed)
            && s.summary == "src/orchestrator.rs"
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Tool && s.summary == "github/search"
    }));
    assert!(steps.iter().any(|s| {
        s.kind == ActivityKind::Thinking && s.summary == "Analyse des tests"
    }));
    assert_eq!(
        summaries,
        vec!["Implémentation terminée avec succès.\nTests verts."]
    );
}
