use meloetta::{
    adapters::codex::Codex,
    agent::{Agent, Outcome, Run, SessionEvent, TokenUsage},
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
                Some(SessionEvent::Activity { key: 4 })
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
            Some(SessionEvent::Activity { key: 4 })
        ));
        assert!(
            matches!(received.recv().await, Some(SessionEvent::Started { key: 4, session_id })
        if session_id == "fixture-thread-fixture-turn")
        );
        assert!(matches!(
            received.recv().await,
            Some(SessionEvent::Activity { key: 4 })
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
                Some(SessionEvent::Activity { key: 4 })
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
