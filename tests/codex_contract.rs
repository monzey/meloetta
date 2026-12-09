use meloetta::{
    adapters::codex::Codex,
    agent::{Agent, Outcome, Run, SessionEvent},
    workflow::CodexSettings,
};
use tokio::sync::{mpsc, watch};

#[tokio::test]
async fn launches_protocol_in_workspace_and_rejects_approval() {
    let dir = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let settings = CodexSettings {
        command: format!("bash '{script}'"),
        ..CodexSettings::default()
    };
    let agent = Codex::new(settings, "MELOETTA_TEST_SECRET".into());
    let (_stop, receiver) = watch::channel(false);
    let (events, mut received) = mpsc::unbounded_channel();
    let cwd = dir.path().canonicalize().unwrap();
    let attempt = agent.run(
        Run {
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
        for _ in 0..3 {
            assert!(matches!(
                received.recv().await,
                Some(SessionEvent::Activity { key: 4 })
            ));
        }
        assert!(
            matches!(received.recv().await, Some(SessionEvent::Started { key: 4, session_id })
        if session_id == "fixture-thread-fixture-turn")
        );
        for _ in 0..2 {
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
