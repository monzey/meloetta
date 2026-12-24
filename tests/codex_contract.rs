use meloetta::{
    adapters::{codex::Codex, github::publish::Publisher},
    agent::{
        ActivityKind, ActivityStatus, Agent, Outcome, Run, SessionEvent, TokenUsage, TurnDecision,
    },
    orchestrator::Orchestrator,
    tracker::{Routing, Ticket, Tracker},
    workflow::CodexSettings,
    workspace::Workspaces,
};
use serde_json::{Value, json};
use std::{
    path::Path,
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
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
            prepared: Default::default(),
            review_target: None,
            agent_kind: meloetta::workflow::AgentKind::Codex,
            key: 4,
            ticket: Default::default(),
            cwd: cwd.clone(),
            prompt: "fixture prompt".into(),
            max_turns: 1,
            secrets: Default::default(),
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
        reply.send(Ok(TurnDecision::Continue)).unwrap();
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
                prepared: Default::default(),
                review_target: None,
                agent_kind: meloetta::workflow::AgentKind::Codex,
                key: 1,
                ticket: Default::default(),
                cwd: dir.path().canonicalize().unwrap(),
                prompt: String::new(),
                max_turns: 1,
                secrets: Default::default(),
            },
            receiver,
            events,
        )
        .await;
    assert_eq!(result, Outcome::Transient("agent_request_timeout"));
}

#[tokio::test]
async fn finishes_the_session_after_the_current_turn_when_continuation_is_denied() {
    let dir = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let agent = Codex::new(
        CodexSettings {
            command: format!("bash '{script}'"),
            ..CodexSettings::default()
        },
        "MELOETTA_TEST_SECRET".into(),
    );
    let (_stop, receiver) = watch::channel(false);
    let (events, mut received) = mpsc::unbounded_channel();
    let attempt = agent.run(
        Run {
            prepared: Default::default(),
            review_target: None,
            key: 4,
            cwd: dir.path().to_path_buf(),
            prompt: "fixture prompt".into(),
            max_turns: 3,
            agent_kind: meloetta::workflow::AgentKind::Codex,
            ticket: Default::default(),
            secrets: Default::default(),
        },
        receiver,
        events,
    );
    let (result, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(attempt, async {
            while let Some(event) = received.recv().await {
                if let SessionEvent::TurnCompleted { reply, .. } = event {
                    reply.send(Ok(TurnDecision::Finish)).unwrap();
                }
            }
        })
    })
    .await
    .unwrap();
    assert_eq!(result, Outcome::Completed);
    let requests = std::fs::read_to_string(dir.path().join("fixture-turn-requests")).unwrap();
    assert_eq!(requests.lines().count(), 1);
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
                    prepared: Default::default(),
                    review_target: None,
                    agent_kind: meloetta::workflow::AgentKind::Codex,
                    key: 1,
                    ticket: Default::default(),
                    cwd: dir.path().canonicalize().unwrap(),
                    prompt: "fixture prompt".into(),
                    max_turns: 1,
                    secrets: Default::default(),
                },
                cancel,
                events,
            )
            .await;
        assert_eq!(result.classification(), &expected, "{scenario}");
    }
}

#[tokio::test]
async fn returns_a_safe_detail_for_failed_turns_and_rejected_requests() {
    let dir = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    for (scenario, reason, expected) in [
        (
            "request_secret",
            Outcome::Permanent("agent_request_rejected"),
            "[REDACTED]".into(),
        ),
        (
            "turn_secret",
            Outcome::Permanent("agent_turn_failed"),
            format!("{} [RED…", "0".repeat(494)),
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
                    prepared: Default::default(),
                    review_target: None,
                    agent_kind: meloetta::workflow::AgentKind::Codex,
                    key: 1,
                    ticket: Default::default(),
                    cwd: dir.path().canonicalize().unwrap(),
                    prompt: "fixture prompt".into(),
                    max_turns: 1,
                    secrets: meloetta::agent::SecretRedactor::new([
                        "opaque!credential@value".into()
                    ]),
                },
                cancel,
                events,
            )
            .await;
        let (outcome, detail) = result.into_parts();
        assert_eq!(outcome, reason, "{scenario}");
        assert_eq!(detail.unwrap().as_str(), expected, "{scenario}");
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
            prepared: Default::default(),
            review_target: None,
            agent_kind: meloetta::workflow::AgentKind::Codex,
            key: 11,
            ticket: Default::default(),
            cwd,
            prompt: "fixture prompt".into(),
            max_turns: 1,
            secrets: Default::default(),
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
                SessionEvent::TurnCompleted { reply, .. } => {
                    reply.send(Ok(TurnDecision::Continue)).unwrap()
                }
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
    assert!(
        steps
            .iter()
            .any(|s| { s.kind == ActivityKind::Tool && s.summary == "github/search" })
    );
    assert!(
        steps
            .iter()
            .any(|s| { s.kind == ActivityKind::Thinking && s.summary == "Analyse des tests" })
    );
    assert_eq!(
        summaries,
        vec!["Implémentation terminée avec succès.\nTests verts."]
    );
    let rows: Vec<_> = meloetta::dashboard::fold_activity(steps)
        .into_iter()
        .map(|step| (step.kind, step.summary, step.status))
        .collect();
    assert!(rows.contains(&(
        ActivityKind::Command,
        "cargo fmt".into(),
        Some(ActivityStatus::Completed)
    )));
    assert!(rows.contains(&(
        ActivityKind::File,
        "src/lib.rs".into(),
        Some(ActivityStatus::Completed)
    )));
    assert!(rows.contains(&(
        ActivityKind::Tool,
        "github/lookup".into(),
        Some(ActivityStatus::Failed)
    )));
    assert!(rows.contains(&(
        ActivityKind::Thinking,
        "Analyse des contrats".into(),
        Some(ActivityStatus::Completed)
    )));
    assert!(rows.contains(&(
        ActivityKind::Thinking,
        "Autre piste".into(),
        Some(ActivityStatus::Completed)
    )));
    assert_eq!(
        rows.iter()
            .filter(|(_, summary, _)| summary == "Analyse" || summary == "Analyse des contrats")
            .count(),
        1
    );
    assert!(rows.iter().any(|(kind, summary, status)| {
        *kind == ActivityKind::Command
            && summary.contains("MELOETTA_TOKEN=[REDACTED]")
            && *status == Some(ActivityStatus::Running)
    }));
    assert!(rows.iter().any(|(kind, summary, status)| {
        *kind == ActivityKind::Command
            && summary == "cargo test --locked"
            && *status == Some(ActivityStatus::Completed)
    }));
}

fn read_json_lines(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

async fn run_recorded_codex(
    settings: CodexSettings,
    cwd: &Path,
    max_turns: u64,
    with_publisher: bool,
) -> (Outcome, Vec<Value>, Vec<Value>) {
    let logs = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let mut agent = Codex::new(
        CodexSettings {
            command: format!("bash '{script}' record '{}'", logs.path().display()),
            ..settings
        },
        "MELOETTA_TEST_SECRET".into(),
    );
    if with_publisher {
        std::fs::create_dir_all(cwd.join(".git")).unwrap();
        let publisher =
            Publisher::new("test/project", "main", "write-token".into(), "read-token").unwrap();
        agent = agent.with_publisher(publisher);
    }
    let (_stop, receiver) = watch::channel(false);
    let (events, mut received) = mpsc::unbounded_channel();
    let attempt = agent.run(
        Run {
            prepared: Default::default(),
            review_target: None,
            agent_kind: meloetta::workflow::AgentKind::Codex,
            key: 1,
            ticket: Default::default(),
            cwd: cwd.to_path_buf(),
            prompt: "fixture prompt".into(),
            max_turns,
            secrets: Default::default(),
        },
        receiver,
        events,
    );
    let (result, ()) = tokio::join!(attempt, async {
        while let Some(event) = received.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                let _ = reply.send(Ok(TurnDecision::Continue));
            }
        }
    });
    let thread_requests = read_json_lines(&logs.path().join("fixture-thread-requests"));
    let turn_requests = read_json_lines(&logs.path().join("fixture-turn-requests"));
    (result, thread_requests, turn_requests)
}

#[tokio::test]
async fn sends_model_only_when_configured_at_thread_start() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().canonicalize().unwrap();
    for (model, effort) in [(None, None), (Some("provider/custom-model"), Some("low"))] {
        let (outcome, threads, turns) = run_recorded_codex(
            CodexSettings {
                model: model.map(str::to_owned),
                reasoning_effort: effort.map(str::to_owned),
                ..CodexSettings::default()
            },
            &cwd,
            2,
            false,
        )
        .await;

        assert_eq!(outcome, Outcome::Completed);
        assert_eq!(threads.len(), 1);
        let expected = model.map(Value::from);
        assert_eq!(threads[0]["params"].get("model"), expected.as_ref());
        assert_eq!(turns.len(), 2);
        for turn in turns {
            assert!(turn["params"].get("model").is_none());
            assert_eq!(
                turn["params"].get("effort"),
                effort.map(Value::from).as_ref()
            );
        }
    }
}

#[tokio::test]
async fn default_and_overridden_codex_policies_are_sent_to_app_server() {
    // Default hardened posture without github_publish.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().canonicalize().unwrap();
    let (outcome, threads, turns) =
        run_recorded_codex(CodexSettings::default(), &cwd, 1, false).await;
    assert_eq!(outcome, Outcome::Completed);
    assert_eq!(threads.len(), 1);
    assert_eq!(turns.len(), 1);
    assert_eq!(threads[0]["params"]["approvalPolicy"], json!("never"));
    assert_eq!(threads[0]["params"]["sandbox"], json!("workspace-write"));
    assert!(threads[0]["params"].get("dynamicTools").is_none());
    assert_eq!(turns[0]["params"]["approvalPolicy"], json!("never"));
    assert_eq!(
        turns[0]["params"]["sandboxPolicy"],
        json!({
            "type": "workspaceWrite",
            "writableRoots": [cwd],
            "networkAccess": false,
            "excludeSlashTmp": true,
            "excludeTmpdirEnvVar": true
        })
    );

    // Default posture with github_publish preserves <cwd>/.git in writableRoots.
    let pub_dir = tempfile::tempdir().unwrap();
    let pub_cwd = pub_dir.path().canonicalize().unwrap();
    let (outcome, threads, turns) =
        run_recorded_codex(CodexSettings::default(), &pub_cwd, 1, true).await;
    assert_eq!(outcome, Outcome::Completed);
    assert!(threads[0]["params"]["dynamicTools"].is_array());
    assert_eq!(
        turns[0]["params"]["sandboxPolicy"],
        json!({
            "type": "workspaceWrite",
            "writableRoots": [pub_cwd, pub_cwd.join(".git")],
            "networkAccess": false,
            "excludeSlashTmp": true,
            "excludeTmpdirEnvVar": true
        })
    );

    // Full pass-through override across multiple continuation turns.
    let override_dir = tempfile::tempdir().unwrap();
    let override_cwd = override_dir.path().canonicalize().unwrap();
    let granular = json!({
        "granular": {
            "sandbox_approval": true,
            "rules": false,
            "mcp_elicitations": false
        }
    });
    let readonly_policy = json!({"type": "readOnly", "networkAccess": false});
    let (outcome, threads, turns) = run_recorded_codex(
        CodexSettings {
            approval_policy: Some(granular.clone()),
            thread_sandbox: Some("read-only".into()),
            turn_sandbox_policy: Some(readonly_policy.clone()),
            ..CodexSettings::default()
        },
        &override_cwd,
        2,
        false,
    )
    .await;
    assert_eq!(outcome, Outcome::Completed);
    assert_eq!(threads.len(), 1);
    assert_eq!(turns.len(), 2);
    assert_eq!(threads[0]["params"]["approvalPolicy"], granular);
    assert_eq!(threads[0]["params"]["sandbox"], json!("read-only"));
    for turn in &turns {
        assert_eq!(turn["params"]["approvalPolicy"], granular);
        assert_eq!(turn["params"]["sandboxPolicy"], readonly_policy);
    }

    // Partial override with github_publish keeps default sandboxPolicy including <cwd>/.git.
    let partial_dir = tempfile::tempdir().unwrap();
    let partial_cwd = partial_dir.path().canonicalize().unwrap();
    let (outcome, threads, turns) = run_recorded_codex(
        CodexSettings {
            approval_policy: Some(json!("on-request")),
            ..CodexSettings::default()
        },
        &partial_cwd,
        1,
        true,
    )
    .await;
    assert_eq!(outcome, Outcome::Completed);
    assert_eq!(threads[0]["params"]["approvalPolicy"], json!("on-request"));
    assert_eq!(threads[0]["params"]["sandbox"], json!("workspace-write"));
    assert_eq!(turns[0]["params"]["approvalPolicy"], json!("on-request"));
    assert_eq!(
        turns[0]["params"]["sandboxPolicy"],
        json!({
            "type": "workspaceWrite",
            "writableRoots": [partial_cwd, partial_cwd.join(".git")],
            "networkAccess": false,
            "excludeSlashTmp": true,
            "excludeTmpdirEnvVar": true
        })
    );

    // Explicit turn_sandbox_policy override with github_publish is sent verbatim.
    let custom_pub_dir = tempfile::tempdir().unwrap();
    let custom_pub_cwd = custom_pub_dir.path().canonicalize().unwrap();
    let custom_policy = json!({"type": "dangerFullAccess"});
    let (outcome, _, turns) = run_recorded_codex(
        CodexSettings {
            turn_sandbox_policy: Some(custom_policy.clone()),
            ..CodexSettings::default()
        },
        &custom_pub_cwd,
        1,
        true,
    )
    .await;
    assert_eq!(outcome, Outcome::Completed);
    assert_eq!(turns[0]["params"]["sandboxPolicy"], custom_policy);
}

#[derive(Clone, Default)]
struct MemoryTracker(Arc<Mutex<Vec<Ticket>>>);

impl Tracker for MemoryTracker {
    async fn issues_by_states(
        &self,
        states: &[String],
        _routing: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|ticket| states.iter().any(|state| state == &ticket.state))
            .cloned()
            .collect())
    }

    async fn refresh(
        &self,
        ticket: &Ticket,
        _routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|item| item.id == ticket.id)
            .cloned())
    }
}

fn init_git_source(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    for args in [
        &["init", "-q", "-b", "main", "--template="][..],
        &["config", "user.name", "Test"][..],
        &["config", "user.email", "test@example.com"][..],
    ] {
        let status = Command::new("git")
            .current_dir(path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    }
    std::fs::write(path.join("README.md"), "fixture\n").unwrap();
    for args in [&["add", "README.md"][..], &["commit", "-qm", "initial"][..]] {
        let status = Command::new("git")
            .current_dir(path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    }
}

fn sample_ticket(id: &str, identifier: &str) -> Ticket {
    Ticket {
        id: id.into(),
        identifier: identifier.into(),
        title: format!("Ticket {identifier}"),
        state: "open".into(),
        labels: vec!["meloetta".into()],
        dispatchable: true,
        ..Ticket::default()
    }
}

async fn wait_for_recorded_count(path: &Path, expected: usize) -> Vec<Value> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let lines = read_json_lines(path);
        if lines.len() >= expected {
            return lines;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {expected} recorded requests in {}, got {}",
            path.display(),
            lines.len()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn hot_reloads_codex_settings_and_preserves_last_valid_config_on_error() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let source = base.join("source");
    let workspaces_root = base.join("workspaces");
    let logs = base.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    init_git_source(&source);

    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let command = format!("bash '{script}' record '{}'", logs.display());
    let workflow_path = base.join("WORKFLOW.md");

    let render_workflow = |extra_top: &str, extra_provider: &str, extra_codex: &str| {
        format!(
            "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_TEST_SECRET\n{extra_provider}  required_labels: [meloetta]\npolling:\n  interval_ms: 40\nworkspace:\n  root: {}\n  source: {}\nagent:\n  kind: codex\n  max_turns: 1\ncodex:\n  command: \"{command}\"\n{extra_codex}{extra_top}---\nWork on {{{{ issue.identifier }}}}\n",
            workspaces_root.display(),
            source.display()
        )
    };

    std::fs::write(&workflow_path, render_workflow("", "", "")).unwrap();
    let tracker = MemoryTracker(Arc::new(Mutex::new(vec![sample_ticket("1", "GH-1")])));
    let tracker_for_config = tracker.clone();
    let runner = Orchestrator::from_workflow(workflow_path.clone(), move |workflow| {
        let settings = &workflow.settings;
        let workspaces = Workspaces::new(&settings.workspace.root, &settings.workspace.source)
            .map_err(|error| format!("invalid workspace: {error}"))?;
        let agent = Codex::new(
            settings.codex.clone(),
            settings.tracker.provider.token_name().into(),
        );
        Ok((workspaces, tracker_for_config.clone(), agent))
    })
    .unwrap();

    let (shutdown, receiver) = watch::channel(false);
    let task = tokio::spawn(runner.run(receiver));

    let thread_log = logs.join("fixture-thread-requests");
    let turn_log = logs.join("fixture-turn-requests");

    // Attempt 1: hardened defaults.
    let threads = wait_for_recorded_count(&thread_log, 1).await;
    let turns = wait_for_recorded_count(&turn_log, 1).await;
    assert_eq!(threads[0]["params"]["approvalPolicy"], json!("never"));
    assert_eq!(threads[0]["params"]["sandbox"], json!("workspace-write"));
    assert_eq!(turns[0]["params"]["approvalPolicy"], json!("never"));
    assert_eq!(
        turns[0]["params"]["sandboxPolicy"]["type"],
        json!("workspaceWrite")
    );
    assert_eq!(
        turns[0]["params"]["sandboxPolicy"]["networkAccess"],
        json!(false)
    );

    // Reload with an unknown top-level key, provider extra, and Codex policy overrides.
    tracker.0.lock().unwrap()[0].state = "closed".into();
    let updated = render_workflow(
        "worker:\n  ssh_hosts: [build-1.internal]\n",
        "    endpoint: https://api.github.example\n",
        "  approval_policy: on-request\n  thread_sandbox: read-only\n  turn_sandbox_policy:\n    type: readOnly\n    networkAccess: false\n",
    );
    std::fs::write(&workflow_path, &updated).unwrap();
    tracker.0.lock().unwrap().push(sample_ticket("2", "GH-2"));

    let threads = wait_for_recorded_count(&thread_log, 2).await;
    let turns = wait_for_recorded_count(&turn_log, 2).await;
    assert_eq!(threads[1]["params"]["approvalPolicy"], json!("on-request"));
    assert_eq!(threads[1]["params"]["sandbox"], json!("read-only"));
    assert_eq!(turns[1]["params"]["approvalPolicy"], json!("on-request"));
    assert_eq!(
        turns[1]["params"]["sandboxPolicy"],
        json!({"type": "readOnly", "networkAccess": false})
    );

    // Changing the model and effort takes effect in the next session.
    tracker.0.lock().unwrap()[1].state = "closed".into();
    let with_model = updated.replace(
        "codex:\n",
        "codex:\n  model: gpt-5.4\n  reasoning_effort: high\n",
    );
    std::fs::write(&workflow_path, with_model).unwrap();
    tracker.0.lock().unwrap().push(sample_ticket("3", "GH-3"));

    let threads = wait_for_recorded_count(&thread_log, 3).await;
    let turns = wait_for_recorded_count(&turn_log, 3).await;
    assert_eq!(turns[2]["params"]["effort"], json!("high"));
    assert_eq!(threads[2]["params"]["model"], json!("gpt-5.4"));

    // Each invalid reload suspends dispatch until corrected.
    tracker.0.lock().unwrap()[2].state = "closed".into();
    tracker.0.lock().unwrap().push(sample_ticket("4", "GH-4"));
    for invalid in [
        "  reasoning_effort: true\n",
        "  model: '   '\n",
        "  turn_sandbox_policy: {}\n",
    ] {
        std::fs::write(&workflow_path, render_workflow("", "", invalid)).unwrap();
        tokio::time::sleep(Duration::from_millis(160)).await;
        assert_eq!(read_json_lines(&thread_log).len(), 3, "{invalid}");
    }

    // Resetting the options to null restores the defaults for ticket 4.
    let reset = render_workflow(
        "",
        "",
        "  reasoning_effort: null\n  model: null\n  approval_policy: null\n  thread_sandbox: null\n  turn_sandbox_policy: null\n",
    );
    std::fs::write(&workflow_path, reset).unwrap();

    let threads = wait_for_recorded_count(&thread_log, 4).await;
    let turns = wait_for_recorded_count(&turn_log, 4).await;
    assert!(turns[3]["params"].get("effort").is_none());
    assert!(threads[3]["params"].get("model").is_none());
    assert_eq!(threads[3]["params"]["approvalPolicy"], json!("never"));
    assert_eq!(threads[3]["params"]["sandbox"], json!("workspace-write"));
    assert_eq!(turns[3]["params"]["approvalPolicy"], json!("never"));
    assert_eq!(
        turns[3]["params"]["sandboxPolicy"]["type"],
        json!("workspaceWrite")
    );
    assert_eq!(
        turns[3]["params"]["sandboxPolicy"]["networkAccess"],
        json!(false)
    );

    shutdown.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn codex_excludes_declared_notification_env_vars() {
    const TEST: &str = "codex_excludes_declared_notification_env_vars";
    if std::env::var_os("MELOETTA_CODEX_NTFY_TEST_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_CODEX_NTFY_TEST_CHILD", "1")
            .env("MELOETTA_NTFY_URL", "https://ntfy.example/secret-topic")
            .env("MELOETTA_NTFY_TOKEN", "tk_secret_codex_token")
            .env("SSL_CERT_FILE", "/tmp/secret-cert-as-ntfy")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/check_notification_env.sh"
    );
    let cwd = tempfile::tempdir().unwrap();
    let canonical = cwd.path().canonicalize().unwrap();
    let agent = Codex::new(
        CodexSettings {
            command: format!("'{script}'"),
            ..CodexSettings::default()
        },
        "MELOETTA_TEST_SECRET".into(),
    )
    .with_removed_envs([
        "MELOETTA_NTFY_URL".into(),
        "MELOETTA_NTFY_TOKEN".into(),
        "SSL_CERT_FILE".into(),
    ]);
    let (_stop, cancel) = watch::channel(false);
    let (events, _receiver) = mpsc::unbounded_channel();
    let _ = agent
        .run(
            Run {
                prepared: Default::default(),
                review_target: None,
                key: 1,
                agent_kind: meloetta::workflow::AgentKind::Codex,
                ticket: Ticket::default(),
                cwd: canonical.clone(),
                prompt: "check env".into(),
                max_turns: 1,
                secrets: Default::default(),
            },
            cancel,
            events,
        )
        .await;
    assert_eq!(
        std::fs::read_to_string(canonical.join("notification_env.txt")).unwrap(),
        "||"
    );
}

#[tokio::test]
async fn first_turn_receives_raster_issue_images_and_keeps_svg_as_files() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().canonicalize().unwrap();
    let folder = cwd.join(".meloetta/attachments");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("01-plan.png"), b"\x89PNG\r\n\x1a\nfake").unwrap();
    std::fs::write(folder.join("02-icon.svg"), b"<svg/>").unwrap();
    std::fs::write(folder.join("04-notes.pdf"), b"%PDF-1.7\n").unwrap();
    std::fs::write(folder.join("05-journal.txt"), b"journal\n").unwrap();
    let logs = tempfile::tempdir().unwrap();
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_app_server.sh"
    );
    let agent = Codex::new(
        CodexSettings {
            command: format!("bash '{script}' record '{}'", logs.path().display()),
            ..CodexSettings::default()
        },
        "MELOETTA_TEST_SECRET".into(),
    );
    let (_stop, receiver) = watch::channel(false);
    let (events, mut received) = mpsc::unbounded_channel();
    let attempt = agent.run(
        Run {
            prepared: Default::default(),
            review_target: None,
            agent_kind: meloetta::workflow::AgentKind::Codex,
            key: 1,
            ticket: Ticket {
                attachments: vec![
                    meloetta::tracker::Attachment {
                        path: ".meloetta/attachments/01-plan.png".into(),
                        alt: "plan".into(),
                        filename: "01-plan.png".into(),
                        status: "available".into(),
                        media: "png".into(),
                        reason: String::new(),
                    },
                    meloetta::tracker::Attachment {
                        path: ".meloetta/attachments/02-icon.svg".into(),
                        alt: "icon".into(),
                        filename: "02-icon.svg".into(),
                        status: "available".into(),
                        media: "svg".into(),
                        reason: String::new(),
                    },
                    meloetta::tracker::Attachment {
                        path: ".meloetta/attachments/03-missing.png".into(),
                        alt: "missing".into(),
                        filename: "03-missing.png".into(),
                        status: "available".into(),
                        media: "png".into(),
                        reason: String::new(),
                    },
                    meloetta::tracker::Attachment {
                        path: "../secret.png".into(),
                        alt: "escape".into(),
                        filename: "secret.png".into(),
                        status: "available".into(),
                        media: "png".into(),
                        reason: String::new(),
                    },
                    meloetta::tracker::Attachment {
                        path: ".meloetta/attachments/04-notes.pdf".into(),
                        alt: "notes".into(),
                        filename: "04-notes.pdf".into(),
                        status: "available".into(),
                        media: "pdf".into(),
                        reason: String::new(),
                    },
                    meloetta::tracker::Attachment {
                        path: ".meloetta/attachments/05-journal.txt".into(),
                        alt: "journal".into(),
                        filename: "05-journal.txt".into(),
                        status: "available".into(),
                        media: "txt".into(),
                        reason: String::new(),
                    },
                ],
                ..Ticket::default()
            },
            cwd: cwd.clone(),
            prompt: "fixture prompt".into(),
            max_turns: 2,
            secrets: Default::default(),
        },
        receiver,
        events,
    );
    let (result, ()) = tokio::join!(attempt, async {
        while let Some(event) = received.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                let _ = reply.send(Ok(TurnDecision::Continue));
            }
        }
    });
    assert_eq!(result, Outcome::Completed);
    let turns = read_json_lines(&logs.path().join("fixture-turn-requests"));
    assert!(turns.len() >= 2, "{turns:?}");
    let first = turns[0]["params"]["input"].as_array().unwrap();
    assert_eq!(first[0]["type"], "text");
    assert_eq!(first[0]["text"], "fixture prompt");
    assert_eq!(first.len(), 2);
    assert_eq!(first[1]["type"], "localImage");
    assert_eq!(
        first[1]["path"],
        cwd.join(".meloetta/attachments/01-plan.png")
            .to_str()
            .unwrap()
    );
    let second = turns[1]["params"]["input"].as_array().unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0]["type"], "text");
    assert!(!second[0]["text"].as_str().unwrap().contains("localImage"));
}
