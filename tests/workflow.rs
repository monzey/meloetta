use meloetta::{
    tracker::{Attachment, Ticket},
    workflow::{AgentKind, Workflow},
};
use serde_json::json;
use std::{fs, os::unix::fs::symlink};

const CONFIG: &str = "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [Meloetta]\nworkspace:\n  root: /tmp/copies\n  source: /tmp/source\n---\n";

#[test]
fn publication_repository_defaults_to_the_tracker_or_accepts_a_separate_repository() {
    let config = CONFIG.replace("workspace:", "github_publish:\n  base: main\nworkspace:");
    let prompt = "Closes {{ publication_issue_prefix }}#12";
    for (field, expected, issue_link) in [
        ("", "test/project", "Closes #12"),
        ("  repository: TEST/PROJECT\n", "TEST/PROJECT", "Closes #12"),
        (
            "  repository: test/rotom\n",
            "test/rotom",
            "Closes test/project#12",
        ),
    ] {
        let config = config.replace("  base: main\n", &format!("  base: main\n{field}"));
        let workflow = Workflow::parse(&format!("{config}{prompt}")).unwrap();
        assert_eq!(
            workflow.render(&Ticket::default(), None).unwrap(),
            issue_link
        );
        let settings = workflow.settings;
        let tracker = settings.tracker.issue_repository();
        assert_eq!(tracker, "test/project");
        let publication = settings.github_publish.unwrap();
        assert_eq!(publication.repository(tracker), expected);
        assert_eq!(publication.head_repository(tracker), expected);
        assert_eq!(settings.workspace.source.to_str(), Some("/tmp/source"));
    }

    for invalid in [
        "''",
        "rotom",
        "/rotom",
        "test/",
        "test/rotom/extra",
        "test/..",
        "https://github.com/test/rotom",
        "'test/ro tom'",
    ] {
        let with_repository = config.replace(
            "  base: main",
            &format!("  base: main\n  repository: {invalid}"),
        );
        let with_head = config.replace(
            "  base: main",
            &format!("  base: main\n  head_repository: {invalid}"),
        );
        assert!(
            Workflow::parse(&with_head)
                .err()
                .unwrap()
                .contains("github_publish.head_repository"),
            "{invalid}"
        );
        assert!(
            Workflow::parse(&with_repository)
                .err()
                .unwrap()
                .contains("github_publish.repository"),
            "{invalid}"
        );
    }
}

#[test]
fn head_repository_is_optional_and_changes_the_review_target() {
    let config = CONFIG.replace(
        "workspace:",
        "github_publish:\n  repository: org/app\n  head_repository: monzey/app\n  base: main\nworkspace:",
    );
    let workflow = Workflow::parse(&config).unwrap();
    let tracker = workflow.settings.tracker.issue_repository();
    let publication = workflow.settings.github_publish.unwrap();
    assert_eq!(publication.repository(tracker), "org/app");
    assert_eq!(publication.head_repository(tracker), "monzey/app");

    let without = CONFIG.replace(
        "workspace:",
        "github_publish:\n  repository: org/app\n  base: main\nworkspace:",
    );
    let without = Workflow::parse(&without)
        .unwrap()
        .settings
        .github_publish
        .unwrap();
    assert_eq!(without.head_repository(tracker), "org/app");
    assert!(without.same_review_target(&without, tracker));
    assert!(!publication.same_review_target(&without, tracker));
}

#[test]
fn antigravity_mode_and_model_are_optional() {
    let defaults = Workflow::parse(CONFIG).unwrap().settings.antigravity;
    assert_eq!(defaults.mode, None);
    assert_eq!(defaults.model, None);

    for mode in ["accept-edits", "auto"] {
        let config = CONFIG.replace(
            "workspace:",
            &format!("agent:\n  kind: antigravity\nantigravity:\n  mode: {mode}\nworkspace:"),
        );
        let antigravity = Workflow::parse(&config).unwrap().settings.antigravity;
        assert_eq!(antigravity.mode.as_deref(), Some(mode));
        assert_eq!(antigravity.model, None);
    }

    let config = CONFIG.replace(
        "workspace:",
        "agent:\n  fallback: [antigravity]\nantigravity:\n  model: 'custom model'\nworkspace:",
    );
    let antigravity = Workflow::parse(&config).unwrap().settings.antigravity;
    assert_eq!(antigravity.mode, None);
    assert_eq!(antigravity.model.as_deref(), Some("custom model"));
}

#[test]
fn antigravity_rejects_invalid_mode_and_model() {
    for (field, values) in [
        (
            "mode",
            &[
                "", "null", "''", "'  '", "default", "plan", "unknown", "' auto '",
            ][..],
        ),
        ("model", &["", "null", "''", "'  '"][..]),
    ] {
        for value in values {
            let config = CONFIG.replace(
                "workspace:",
                &format!("antigravity:\n  {field}: {value}\nworkspace:"),
            );
            let error = Workflow::parse(&config).err().unwrap();
            assert!(error.contains(&format!("antigravity.{field}")), "{error}");
        }

        for value in ["true", "42", "[custom]"] {
            let config = CONFIG.replace(
                "workspace:",
                &format!("antigravity:\n  {field}: {value}\nworkspace:"),
            );
            assert!(Workflow::parse(&config).is_err(), "{field}: {value}");
        }
    }
}

#[test]
fn dashboard_port_is_optional_and_accepts_zero() {
    assert_eq!(Workflow::parse(CONFIG).unwrap().settings.server.port, None);
    for port in [0, 4100, u16::MAX] {
        let config = CONFIG.replace(
            "workspace:",
            &format!("server:\n  port: {port}\nworkspace:"),
        );
        assert_eq!(
            Workflow::parse(&config).unwrap().settings.server.port,
            Some(port)
        );
    }
    for port in ["-1", "65536", "1.5"] {
        let config = CONFIG.replace(
            "workspace:",
            &format!("server:\n  port: {port}\nworkspace:"),
        );
        assert!(Workflow::parse(&config).is_err());
    }
}

#[test]
fn loaded_root_is_relative_to_the_selected_workflow_entry() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let config_dir = base.join("config");
    fs::create_dir(&config_dir).unwrap();
    let workflow_path = config_dir.join("WORKFLOW.md");
    let command = "env BASE=~/bin $CODEX_COMMAND";
    let config = CONFIG.replace("/tmp/copies", "copies").replace(
        "workspace:",
        &format!("codex:\n  command: {command}\nworkspace:"),
    );
    fs::write(&workflow_path, config).unwrap();
    let alias = base.join("WORKFLOW.md");
    symlink(&workflow_path, &alias).unwrap();

    for (path, expected) in [
        (workflow_path, config_dir.join("copies")),
        (alias, base.join("copies")),
    ] {
        let workflow = Workflow::load(&path).unwrap();
        assert_eq!(workflow.settings.workspace.root, expected);
        assert_eq!(workflow.settings.codex.command, command);
    }
}

#[test]
fn template_renders_ticket_and_rejects_unknown_variables() {
    let ticket = Ticket {
        identifier: "T-1".into(),
        description: Some("Change the fixture".into()),
        ..Ticket::default()
    };
    let workflow = Workflow::parse(&format!("{CONFIG}{{{{ issue.description }}}}")).unwrap();
    assert_eq!(
        workflow.render(&ticket, None).unwrap(),
        "Change the fixture"
    );
    let workflow = Workflow::parse(&format!("{CONFIG}{{{{ missing }}}}")).unwrap();
    assert!(workflow.render(&ticket, None).is_err());
    assert!(Workflow::parse(&format!("{CONFIG}{{{{ issue.title | missing }}}}")).is_err());
}

#[test]
fn template_exposes_issue_attachments_and_stays_quiet_when_empty() {
    let workflow = Workflow::parse(include_str!("../WORKFLOW.md")).unwrap();
    let plain = Ticket {
        identifier: "GH-126".into(),
        title: "Images".into(),
        description: Some("Décris le correctif.".into()),
        ..Ticket::default()
    };
    let without = workflow.render(&plain, None).unwrap();
    assert!(!without.contains("Pièces jointes du ticket"));
    assert!(without.contains("Décris le correctif."));
    let mut with_images = plain.clone();
    with_images.attachments = vec![
        Attachment {
            path: ".meloetta/attachments/01-plan.png".into(),
            alt: "plan".into(),
            filename: "01-plan.png".into(),
            status: "available".into(),
            media: "png".into(),
            reason: String::new(),
        },
        Attachment {
            path: String::new(),
            alt: "cassée".into(),
            filename: "02-image.bin".into(),
            status: "unavailable".into(),
            media: String::new(),
            reason: "host_rejected".into(),
        },
    ];
    let rendered = workflow.render(&with_images, None).unwrap();
    assert!(rendered.contains("Pièces jointes du ticket"));
    assert!(rendered.contains("`.meloetta/attachments/01-plan.png`"));
    assert!(rendered.contains("01-plan.png"));
    assert!(rendered.contains("plan"));
    assert!(rendered.contains("indisponible"));
    assert!(rendered.contains("host_rejected"));
}

#[test]
fn missing_invalid_and_out_of_profile_workflows_fail() {
    assert!(Workflow::load(std::path::Path::new("/nonexistent/meloetta-test")).is_err());
    assert!(Workflow::parse("---\n- invalid\n---").is_err());
    assert!(Workflow::parse("no front matter").is_err());
    assert!(Workflow::parse(&CONFIG.replace("$TRACKER_TOKEN", "literal")).is_err());
    for invalid in [
        CONFIG.replace("kind: github\n", "kind: github\n  unknown_tracker: true\n"),
        CONFIG.replace(
            "source: /tmp/source\n",
            "source: /tmp/source\n  unknown_workspace: 1\n",
        ),
        CONFIG.replace("workspace:", "polling:\n  unknown_polling: 1\nworkspace:"),
        CONFIG.replace("workspace:", "agent:\n  unknown_agent: 1\nworkspace:"),
        CONFIG.replace("workspace:", "codex:\n  unknown_codex: 1\nworkspace:"),
        CONFIG.replace("workspace:", "antigravity:\n  unknown_agy: 1\nworkspace:"),
        CONFIG.replace("workspace:", "grok:\n  unknown_grok: 1\nworkspace:"),
        CONFIG.replace("workspace:", "server:\n  unknown_server: 1\nworkspace:"),
        CONFIG.replace(
            "workspace:",
            "github_publish:\n  base: main\n  unknown_pub: 1\nworkspace:",
        ),
    ] {
        assert!(Workflow::parse(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn ignores_unknown_top_level_keys_and_preserves_provider_extras() {
    let extended = CONFIG
        .replace(
            "token: $TRACKER_TOKEN\n",
            "token: $TRACKER_TOKEN\n    endpoint: https://api.github.example\n    retries: 3\n    strict_tls: true\n    tags: [alpha, beta]\n    nested:\n      mode: custom\n    optional: null\n",
        )
        .replace(
            "workspace:",
            "worker:\n  ssh_hosts: [build-1.internal]\n  max_concurrent_agents_per_host: 2\nfuture_extension: true\nunknown_section: {}\nempty_extension: null\ncustom_list: [1, 2]\nworkspace:",
        );
    let workflow = Workflow::parse(&extended).unwrap();
    let provider = &workflow.settings.tracker.provider;
    assert_eq!(provider.issue_repository(), "test/project");
    assert_eq!(provider.token_name(), "TRACKER_TOKEN");
    assert_eq!(
        provider.extra().get("endpoint"),
        Some(&json!("https://api.github.example"))
    );
    assert_eq!(provider.extra().get("retries"), Some(&json!(3)));
    assert_eq!(provider.extra().get("strict_tls"), Some(&json!(true)));
    assert_eq!(
        provider.extra().get("tags"),
        Some(&json!(["alpha", "beta"]))
    );
    assert_eq!(
        provider.extra().get("nested"),
        Some(&json!({"mode": "custom"}))
    );
    assert_eq!(provider.extra().get("optional"), Some(&json!(null)));

    let base = Workflow::parse(CONFIG).unwrap();
    assert!(base.settings.tracker.provider.extra().is_empty());
    assert_ne!(
        workflow.settings.tracker.provider,
        base.settings.tracker.provider
    );

    for invalid in [
        extended.replace("repository: test/project", "repository: invalid-scope"),
        extended.replace("token: $TRACKER_TOKEN", "token: raw-secret"),
        extended.replace("    repository: test/project\n", ""),
        extended.replace("    token: $TRACKER_TOKEN\n", ""),
    ] {
        assert!(Workflow::parse(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn codex_model_is_optional_and_requires_a_nonempty_string() {
    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replace("workspace:", &format!("{extra}workspace:")));

    for (extra, expected) in [
        ("", None),
        ("codex: {}\n", None),
        ("codex:\n  model: null\n", None),
        ("codex:\n  model: gpt-5.4\n", Some("gpt-5.4")),
        (
            "codex:\n  model: ' provider/custom-model '\n",
            Some(" provider/custom-model "),
        ),
    ] {
        assert_eq!(
            parse(extra).unwrap().settings.codex.model.as_deref(),
            expected,
            "{extra}"
        );
    }

    for model in ["''", "'   '", "\"\\t\\n\""] {
        let config = format!("agent:\n  kind: grok\ncodex:\n  model: {model}\n");
        assert_eq!(
            parse(&config).err().as_deref(),
            Some("codex.model must be nonempty"),
            "{config}"
        );
    }

    for model in ["123", "true", "[gpt-5.4]", "{name: gpt-5.4}"] {
        let config = format!("codex:\n  model: {model}\n");
        assert!(parse(&config).is_err(), "{config}");
    }
}

#[test]
fn codex_policies_default_to_none_and_validate_pass_through_shapes() {
    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replace("workspace:", &format!("{extra}workspace:")));

    for empty in [
        "",
        "codex: {}\n",
        "codex:\n  approval_policy: null\n  thread_sandbox: null\n  turn_sandbox_policy: null\n",
    ] {
        let codex = parse(empty).unwrap().settings.codex;
        assert_eq!(codex.approval_policy, None, "{empty}");
        assert_eq!(codex.thread_sandbox, None, "{empty}");
        assert_eq!(codex.turn_sandbox_policy, None, "{empty}");
    }

    for (raw, expected) in [
        ("codex:\n  approval_policy: never\n", json!("never")),
        (
            "codex:\n  approval_policy: on-request\n",
            json!("on-request"),
        ),
        ("codex:\n  approval_policy: untrusted\n", json!("untrusted")),
        (
            "codex:\n  approval_policy: future-policy\n",
            json!("future-policy"),
        ),
        (
            "codex:\n  approval_policy:\n    granular:\n      sandbox_approval: true\n      rules: false\n      mcp_elicitations: false\n",
            json!({
                "granular": {
                    "sandbox_approval": true,
                    "rules": false,
                    "mcp_elicitations": false
                }
            }),
        ),
        (
            "codex:\n  approval_policy:\n    custom_rule:\n      allow: true\n",
            json!({"custom_rule": {"allow": true}}),
        ),
    ] {
        assert_eq!(
            parse(raw).unwrap().settings.codex.approval_policy,
            Some(expected),
            "{raw}"
        );
    }

    for mode in [
        "workspace-write",
        "read-only",
        "danger-full-access",
        "future-sandbox",
    ] {
        let codex = parse(&format!("codex:\n  thread_sandbox: {mode}\n"))
            .unwrap()
            .settings
            .codex;
        assert_eq!(codex.thread_sandbox.as_deref(), Some(mode));
    }

    for (raw, expected) in [
        (
            "codex:\n  turn_sandbox_policy:\n    type: readOnly\n    networkAccess: false\n",
            json!({"type": "readOnly", "networkAccess": false}),
        ),
        (
            "codex:\n  turn_sandbox_policy:\n    type: dangerFullAccess\n",
            json!({"type": "dangerFullAccess"}),
        ),
        (
            "codex:\n  turn_sandbox_policy:\n    type: externalSandbox\n    networkAccess: restricted\n",
            json!({"type": "externalSandbox", "networkAccess": "restricted"}),
        ),
        (
            "codex:\n  turn_sandbox_policy:\n    type: workspaceWrite\n    writableRoots: [/tmp/work]\n    networkAccess: true\n    excludeSlashTmp: false\n    excludeTmpdirEnvVar: false\n",
            json!({
                "type": "workspaceWrite",
                "writableRoots": ["/tmp/work"],
                "networkAccess": true,
                "excludeSlashTmp": false,
                "excludeTmpdirEnvVar": false
            }),
        ),
        (
            "codex:\n  turn_sandbox_policy:\n    type: futureSandbox\n    extraFlag: 42\n",
            json!({"type": "futureSandbox", "extraFlag": 42}),
        ),
    ] {
        assert_eq!(
            parse(raw).unwrap().settings.codex.turn_sandbox_policy,
            Some(expected),
            "{raw}"
        );
    }

    for invalid in [
        "codex:\n  approval_policy: \"\"\n",
        "codex:\n  approval_policy: \"   \"\n",
        "codex:\n  approval_policy: \"line1\\nline2\"\n",
        "codex:\n  approval_policy: 123\n",
        "codex:\n  approval_policy: true\n",
        "codex:\n  approval_policy: []\n",
        "codex:\n  approval_policy: {}\n",
        "codex:\n  approval_policy:\n    granular: null\n",
        "codex:\n  approval_policy:\n    granular: {}\n",
        "codex:\n  approval_policy:\n    granular: bad\n",
        "codex:\n  thread_sandbox: \"\"\n",
        "codex:\n  thread_sandbox: \"   \"\n",
        "codex:\n  thread_sandbox: \"line1\\nline2\"\n",
        "codex:\n  thread_sandbox: 123\n",
        "codex:\n  thread_sandbox: true\n",
        "codex:\n  thread_sandbox: []\n",
        "codex:\n  thread_sandbox: {}\n",
        "codex:\n  turn_sandbox_policy: workspaceWrite\n",
        "codex:\n  turn_sandbox_policy: 123\n",
        "codex:\n  turn_sandbox_policy: true\n",
        "codex:\n  turn_sandbox_policy: []\n",
        "codex:\n  turn_sandbox_policy: {}\n",
        "codex:\n  turn_sandbox_policy:\n    networkAccess: false\n",
        "codex:\n  turn_sandbox_policy:\n    type: \"\"\n",
        "codex:\n  turn_sandbox_policy:\n    type: \"   \"\n",
        "codex:\n  turn_sandbox_policy:\n    type: \"bad\\nvalue\"\n",
        "codex:\n  turn_sandbox_policy:\n    type: 42\n",
        "codex:\n  turn_sandbox_policy:\n    type: null\n",
        "codex:\n  turn_sandbox_policy:\n    type: workspaceWrite\n    writableRoots: /tmp\n",
        "codex:\n  turn_sandbox_policy:\n    type: workspaceWrite\n    writableRoots: [\"\"]\n",
        "codex:\n  turn_sandbox_policy:\n    type: workspaceWrite\n    writableRoots: [123]\n",
        "agent:\n  kind: antigravity\ncodex:\n  turn_sandbox_policy: {}\n",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn max_turns_defaults_to_twenty_and_requires_a_positive_integer() {
    let parse = |value: &str| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!("agent:\n  max_turns: {value}\nworkspace:"),
        ))
    };
    assert_eq!(
        Workflow::parse(CONFIG).unwrap().settings.agent.max_turns,
        20
    );
    for value in ["1", "2", "18446744073709551615"] {
        assert!(parse(value).is_ok(), "{value}");
    }
    for value in ["0", "-1", "1.5", "invalid"] {
        assert!(parse(value).is_err(), "{value}");
    }
}

#[test]
fn max_consecutive_failures_is_optional_and_requires_a_positive_integer() {
    let parse = |value: &str| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!("agent:\n  max_consecutive_failures: {value}\nworkspace:"),
        ))
    };
    assert_eq!(
        Workflow::parse(CONFIG)
            .unwrap()
            .settings
            .agent
            .max_consecutive_failures,
        None
    );
    assert_eq!(
        parse("null")
            .unwrap()
            .settings
            .agent
            .max_consecutive_failures,
        None
    );
    for (raw, expected) in [("1", 1), ("5", 5), ("18446744073709551615", u64::MAX)] {
        assert_eq!(
            parse(raw).unwrap().settings.agent.max_consecutive_failures,
            Some(expected),
            "{raw}"
        );
    }
    assert!(
        parse("0")
            .err()
            .unwrap()
            .contains("agent.max_consecutive_failures")
    );
    for invalid in ["-1", "1.5", "five", "true"] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn concurrency_limits_accept_positive_global_and_ignore_invalid_state_entries() {
    let parse = |settings: &str| {
        Workflow::parse(&CONFIG.replace("workspace:", &format!("agent:\n{settings}workspace:")))
    };
    for value in ["1", "3", "18446744073709551615"] {
        assert!(parse(&format!("  max_concurrent_agents: {value}\n")).is_ok());
    }
    for value in ["0", "-1", "1.5", "invalid"] {
        assert!(parse(&format!("  max_concurrent_agents: {value}\n")).is_err());
    }
    let default = Workflow::parse(CONFIG).unwrap().settings.agent;
    assert_eq!(default.max_concurrent_agents, 10);
    assert_eq!(default.state_limit("open"), 10);

    let limits = parse(
        "  max_concurrent_agents: 4\n  max_concurrent_agents_by_state: \
         {' OPEN ': 2, open: 3, closed: 0, queued: -1, paused: nope, draft: 1.5, 42: 2}\n",
    )
    .unwrap()
    .settings
    .agent;
    assert_eq!(limits.state_limit(" Open "), 2);
    for state in ["closed", "queued", "paused", "draft", "42", "missing"] {
        assert_eq!(limits.state_limit(state), 4, "{state}");
    }
}

#[test]
fn codex_stall_timeout_defaults_and_accepts_signed_integers() {
    let parse = |value: &str| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!("codex:\n  stall_timeout_ms: {value}\nworkspace:"),
        ))
    };
    assert_eq!(
        Workflow::parse(CONFIG)
            .unwrap()
            .settings
            .codex
            .stall_timeout_ms,
        300_000
    );
    for value in [250, 0, -1, i64::MIN, i64::MAX] {
        assert_eq!(
            parse(&value.to_string())
                .unwrap()
                .settings
                .codex
                .stall_timeout_ms,
            value
        );
    }
    assert!(parse("1.5").is_err());
}

#[test]
fn publish_instructions_are_opt_in() {
    let content = include_str!("../WORKFLOW.md");
    let (_, template) = content.split_once("\n---\n").unwrap();
    let ticket = Ticket {
        identifier: "GH-46".into(),
        description: Some("Changement vérifiable".into()),
        ..Ticket::default()
    };
    let render = |source: &str| {
        Workflow::parse(source)
            .unwrap()
            .render(&ticket, None)
            .unwrap()
    };
    assert!(render(content).contains("Changement vérifiable"));
    // The repository workflow opts in through review.status (GitHub Projects)
    // or review.label. Either value renders the review instructions.
    assert!(render(content).contains("`github_review_feedback`"));
    assert!(render(content).contains("`github_handoff`"));
    assert!(!render(&format!("{CONFIG}{template}")).contains("`github_publish`"));
    let enabled = CONFIG.replace(
        "workspace:",
        "github_publish:\n  base: release/stable\nworkspace:",
    );
    let prompt = render(&format!("{enabled}{template}"));
    assert!(prompt.contains("`github_publish`"));
    assert!(prompt.contains("`.github/PULL_REQUEST_TEMPLATE.md`"));
    assert!(prompt.contains("`body`"));
    assert!(prompt.contains("`GH-46 — <résumé concis>`"));
    assert!(prompt.contains("release/stable"));
    assert!(!prompt.contains("`github_handoff`"));
    assert!(!prompt.contains("automatic_review_pending"));
    assert!(!prompt.contains("MELOETTA_GITHUB_PUBLISH_TOKEN"));
}

#[test]
fn repository_workflow_enables_automatic_review() {
    let workflow = Workflow::parse(include_str!("../WORKFLOW.md")).unwrap();
    let review = workflow
        .settings
        .github_publish
        .as_ref()
        .and_then(|publication| publication.review.as_ref())
        .expect("review");
    assert_eq!(review.status.as_deref(), Some("In Review"));
    assert_eq!(review.workflow, "nix.yml");
    assert!(review.label.is_none());
    let automatic = review.automatic.as_ref().expect("automatic review");
    assert_eq!(automatic.agent, AgentKind::Codex);
    assert_eq!(automatic.max_rounds.get(), 3);
    for phrase in [
        "spec.md",
        "plan.md",
        "tasks.md",
        "AGENTS.md",
        "SPEC.md",
        "constitution",
        "secret",
        "tests",
        "docs/",
        "README.md",
        "fichier",
        "risque",
        "exemple",
    ] {
        assert!(
            automatic.instructions.contains(phrase),
            "missing reviewer instruction {phrase}"
        );
    }

    let ticket = Ticket {
        identifier: "GH-135".into(),
        title: "Activer la revue".into(),
        description: Some("Boucle automatique".into()),
        ..Ticket::default()
    };
    let prompt = workflow.render(&ticket, None).unwrap();
    assert!(prompt.contains("Boucle automatique"));
    assert!(prompt.contains("`automatic_review_pending`"));
    assert!(prompt.contains("lance la revue automatique"));
    assert!(prompt.contains("revue automatique qui a demandé des corrections"));
}

#[test]
fn review_requires_a_routing_label_and_a_workflow_file() {
    let parse = |label: &str, file: &str| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!("github_publish:\n  base: main\n  review:\n    label: '{label}'\n    workflow: '{file}'\nworkspace:"),
        ))
    };
    assert!(parse(" MELOETTA ", "nix.yml").is_ok());
    assert!(parse("elsewhere", "nix.yml").is_err());
    assert!(parse("meloetta", "../nix.yml").is_err());
    assert!(parse("meloetta", "").is_err());
}

#[test]
fn blocked_reporting_is_optional_validated_and_excludes_blocked_tickets() {
    let parse = |extra: &str| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!("github_publish:\n  base: main\n{extra}workspace:"),
        ))
    };

    assert_eq!(
        parse("").unwrap().settings.github_publish.unwrap().blocked,
        None
    );

    let inactive = parse("  blocked: {}\n")
        .unwrap()
        .settings
        .github_publish
        .unwrap()
        .blocked
        .unwrap();
    assert_eq!(inactive.label, None);
    assert!(!inactive.comment);
    assert!(!inactive.is_active());

    let label_only = parse("  blocked:\n    label: ' meloetta-blocked '\n")
        .unwrap()
        .settings
        .github_publish
        .unwrap()
        .blocked
        .unwrap();
    assert_eq!(label_only.label.as_deref(), Some("meloetta-blocked"));
    assert!(!label_only.comment);
    assert!(label_only.is_active());

    let comment_only = parse("  blocked:\n    comment: true\n")
        .unwrap()
        .settings
        .github_publish
        .unwrap()
        .blocked
        .unwrap();
    assert_eq!(comment_only.label, None);
    assert!(comment_only.comment);
    assert!(comment_only.is_active());

    let workflow = parse("  blocked:\n    label: Meloetta-Blocked\n    comment: true\n").unwrap();
    let blocked = workflow
        .settings
        .github_publish
        .as_ref()
        .unwrap()
        .blocked
        .as_ref()
        .unwrap();
    assert_eq!(blocked.label.as_deref(), Some("Meloetta-Blocked"));
    assert!(blocked.comment);

    let mut ticket = Ticket {
        id: "1".into(),
        identifier: "GH-70".into(),
        title: "Blocked".into(),
        state: "open".into(),
        labels: vec!["meloetta".into()],
        dispatchable: true,
        ..Ticket::default()
    };
    assert!(workflow.eligible(&ticket));
    ticket.labels.push("meloetta-blocked".into());
    assert!(workflow.has_blocked_label(&ticket));
    assert!(!workflow.eligible(&ticket));

    for invalid in [
        "  blocked:\n    label: ''\n",
        "  blocked:\n    label: '   '\n",
        "  blocked:\n    label: \"line1\\nline2\"\n",
        "  blocked:\n    label: MELOETTA\n",
        "  blocked:\n    comment: 'yes'\n",
        "  blocked:\n    unknown: true\n",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn selects_agent_at_workflow_level() {
    use meloetta::workflow::AgentKind;

    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replace("workspace:", &format!("{extra}workspace:")));
    assert_eq!(parse("").unwrap().settings.agent.kind, AgentKind::Codex);
    let antigravity = "agent:\n  kind: antigravity\n";
    let config = parse(antigravity).unwrap().settings;
    assert_eq!(config.agent.kind, AgentKind::Antigravity);
    assert_eq!(config.antigravity.executable, std::path::Path::new("agy"));
    assert!(
        parse("agent:\n  kind: unknown\n")
            .err()
            .unwrap()
            .contains("agent.kind")
    );
    for publication in [
        "github_publish:\n  base: main\n",
        "github_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\n",
    ] {
        let config = parse(&format!("{antigravity}{publication}"))
            .unwrap()
            .settings;
        assert_eq!(config.agent.kind, AgentKind::Antigravity);
        assert!(config.github_publish.is_some());
    }
    assert!(
        parse(&format!(
            "{antigravity}antigravity:\n  turn_timeout_ms: 0\n"
        ))
        .is_err()
    );
}

#[test]
fn agent_fallback_extends_the_preference_order_and_validates_every_agent() {
    use meloetta::workflow::AgentKind::{Antigravity, Codex, Grok};

    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replace("workspace:", &format!("{extra}workspace:")));
    for (config, expected) in [
        ("", vec![Codex]),
        ("agent:\n  kind: antigravity\n", vec![Antigravity]),
        ("agent:\n  kind: grok\n", vec![Grok]),
        (
            "agent:\n  fallback: [antigravity]\n",
            vec![Codex, Antigravity],
        ),
        (
            "agent:\n  fallback: [antigravity, grok]\n",
            vec![Codex, Antigravity, Grok],
        ),
        (
            "agent:\n  kind: antigravity\n  fallback: [codex]\n",
            vec![Antigravity, Codex],
        ),
        (
            "agent:\n  kind: grok\n  fallback: [antigravity, codex]\n",
            vec![Grok, Antigravity, Codex],
        ),
    ] {
        assert_eq!(
            parse(config)
                .unwrap()
                .settings
                .agent
                .preference()
                .collect::<Vec<_>>(),
            expected,
        );
    }
    let grok = parse("agent:\n  kind: grok\n").unwrap().settings.grok;
    assert_eq!(grok.executable, std::path::Path::new("grok"));
    assert_eq!(grok.turn_timeout_ms, 3_600_000);
    assert_eq!(grok.stall_timeout_ms, 300_000);
    assert_eq!(grok.model, None);
    assert_eq!(grok.permission_mode, None);
    assert_eq!(grok.sandbox, None);

    let configured = parse(
        "agent:\n  kind: grok\ngrok:\n  executable: /usr/local/bin/grok\n  turn_timeout_ms: 120000\n  stall_timeout_ms: 0\n  model: grok-4\n  permission_mode: bypassPermissions\n  sandbox: disabled\n",
    )
    .unwrap()
    .settings
    .grok;
    assert_eq!(
        configured.executable,
        std::path::Path::new("/usr/local/bin/grok")
    );
    assert_eq!(configured.turn_timeout_ms, 120_000);
    assert_eq!(configured.stall_timeout_ms, 0);
    assert_eq!(configured.model.as_deref(), Some("grok-4"));
    assert_eq!(
        configured.permission_mode.as_deref(),
        Some("bypassPermissions")
    );
    assert_eq!(configured.sandbox.as_deref(), Some("disabled"));

    for invalid in [
        "agent:\n  fallback: [unknown]\n",
        "agent:\n  fallback: [codex]\n",
        "agent:\n  fallback: [antigravity, antigravity]\n",
        "agent:\n  kind: grok\n  fallback: [grok]\n",
        "agent:\n  fallback: [antigravity]\nantigravity:\n  turn_timeout_ms: 0\n",
        "agent:\n  fallback: [grok]\ngrok:\n  turn_timeout_ms: 0\n",
        "agent:\n  kind: grok\ngrok:\n  model: \"   \"\n",
        "agent:\n  kind: grok\ngrok:\n  permission_mode: invalid\n",
        "agent:\n  kind: grok\ngrok:\n  sandbox: \"\"\n",
        "agent:\n  kind: antigravity\n  fallback: [codex]\ncodex:\n  read_timeout_ms: 0\n",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn hooks_default_to_sixty_seconds_and_validate_scripts_and_timeout() {
    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replace("workspace:", &format!("{extra}workspace:")));

    for empty in ["", "hooks: {}\n"] {
        let hooks = parse(empty).unwrap().settings.hooks;
        assert_eq!(hooks.after_create, None);
        assert_eq!(hooks.before_run, None);
        assert_eq!(hooks.after_run, None);
        assert_eq!(hooks.before_remove, None);
        assert_eq!(hooks.timeout_ms, 60_000);
    }

    let configured = parse(
        "hooks:\n  after_create: |\n    echo create\n    touch .created\n  before_run: echo before\n  after_run: \"   \\n  \"\n  before_remove: null\n  timeout_ms: 1500\n",
    )
    .unwrap()
    .settings
    .hooks;
    assert_eq!(
        configured.after_create.as_deref(),
        Some("echo create\ntouch .created\n")
    );
    assert_eq!(configured.before_run.as_deref(), Some("echo before"));
    assert_eq!(configured.after_run, None);
    assert_eq!(configured.before_remove, None);
    assert_eq!(configured.timeout_ms, 1_500);

    for invalid in [
        "hooks:\n  timeout_ms: 0\n",
        "hooks:\n  timeout_ms: -1\n",
        "hooks:\n  timeout_ms: 1.5\n",
        "hooks:\n  timeout_ms: fast\n",
        "hooks:\n  unknown_hook: echo nope\n",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn claude_is_selectable_and_uses_validated_settings() {
    use meloetta::workflow::AgentKind;
    let defaults = Workflow::parse(&format!("{}\n", CONFIG))
        .unwrap()
        .settings
        .claude;
    assert_eq!(defaults.executable, std::path::Path::new("claude"));
    assert_eq!(defaults.turn_timeout_ms, 3_600_000);
    assert_eq!(defaults.stall_timeout_ms, 300_000);
    assert!(defaults.model.is_none() && defaults.permission_mode.is_none());

    let selection =
        |extra: &str| Workflow::parse(&CONFIG.replacen("\n---\n", &format!("\n{extra}---\n"), 1));
    let parsed = selection(
        "agent:\n  kind: codex\n  fallback: [antigravity, claude, grok]\nclaude:\n  executable: /opt/claude\n  turn_timeout_ms: 12\n  stall_timeout_ms: -1\n  model: sonnet\n  permission_mode: dontAsk\n",
    )
    .unwrap()
    .settings;
    assert_eq!(
        parsed.agent.preference().collect::<Vec<_>>(),
        [
            AgentKind::Codex,
            AgentKind::Antigravity,
            AgentKind::Claude,
            AgentKind::Grok
        ]
    );
    assert_eq!(
        parsed.claude.executable,
        std::path::Path::new("/opt/claude")
    );
    assert_eq!(parsed.claude.turn_timeout_ms, 12);
    assert_eq!(parsed.claude.stall_timeout_ms, -1);
    assert_eq!(parsed.claude.model.as_deref(), Some("sonnet"));
    assert_eq!(parsed.claude.permission_mode.as_deref(), Some("dontAsk"));
    for (field, value) in [
        ("turn_timeout_ms", "0"),
        ("model", "' '"),
        ("permission_mode", "invalid"),
    ] {
        for agent in ["  kind: claude\n", "  fallback: [claude]\n"] {
            let error = selection(&format!("agent:\n{agent}claude:\n  {field}: {value}\n"))
                .err()
                .unwrap();
            assert!(error.contains(&format!("claude.{field}")), "{error}");
        }
    }
}

#[test]
fn notifications_section_is_optional_validates_ntfy_and_resolves_env_vars() {
    use meloetta::workflow::NotificationKind;
    use std::time::Duration;

    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replacen("\n---\n", &format!("\n{extra}---\n"), 1));

    // Absent, null, empty, or ntfy: null -> disabled with no prerequisites
    for section in [
        "",
        "notifications: null\n",
        "notifications: {}\n",
        "notifications:\n  ntfy: null\n",
    ] {
        let parsed = parse(section).unwrap().settings;
        assert!(
            parsed
                .notifications
                .as_ref()
                .and_then(|n| n.ntfy.as_ref())
                .is_none(),
            "{section}"
        );
        assert!(parsed.notification_secret_envs().is_empty(), "{section}");
    }

    // Defaults + $VAR_NAME references + hooks unaffected
    let parsed = parse(
        "hooks:\n  before_run: echo ok\nnotifications:\n  ntfy:\n    url: $MELOETTA_NTFY_URL\n    token: $MELOETTA_NTFY_TOKEN\n",
    )
    .unwrap()
    .settings;
    assert_eq!(parsed.hooks.before_run.as_deref(), Some("echo ok"));
    assert_eq!(
        parsed.notification_secret_envs(),
        vec![
            "MELOETTA_NTFY_URL".to_owned(),
            "MELOETTA_NTFY_TOKEN".to_owned()
        ]
    );
    let ntfy = parsed
        .notifications
        .as_ref()
        .unwrap()
        .ntfy
        .as_ref()
        .unwrap();
    assert_eq!(ntfy.url, "$MELOETTA_NTFY_URL");
    assert_eq!(ntfy.token.as_deref(), Some("$MELOETTA_NTFY_TOKEN"));
    assert_eq!(
        ntfy.events,
        vec![NotificationKind::PrPublished, NotificationKind::ReviewReady]
    );
    assert_eq!(ntfy.timeout_ms, 10_000);

    // Resolution when both vars are set
    let resolved = ntfy
        .resolve_with(|name| match name {
            "MELOETTA_NTFY_URL" => Some("https://ntfy.example/meloetta-topic".into()),
            "MELOETTA_NTFY_TOKEN" => Some("tk_secret_token".into()),
            _ => None,
        })
        .unwrap();
    assert_eq!(resolved.url, "https://ntfy.example/meloetta-topic");
    assert_eq!(resolved.token.as_deref(), Some("tk_secret_token"));
    assert_eq!(resolved.timeout, Duration::from_secs(10));

    // Unset or blank token env var is treated as missing (None), while url env var missing is rejected
    let resolved_no_token = ntfy
        .resolve_with(|name| match name {
            "MELOETTA_NTFY_URL" => Some("https://ntfy.example/meloetta-topic".into()),
            "MELOETTA_NTFY_TOKEN" => Some("   ".into()),
            _ => None,
        })
        .unwrap();
    assert_eq!(resolved_no_token.token, None);

    let missing_url = ntfy
        .resolve_with(|name| match name {
            "MELOETTA_NTFY_URL" => Some("   ".into()),
            _ => None,
        })
        .unwrap_err();
    assert!(
        missing_url.contains("notifications.ntfy.url"),
        "{missing_url}"
    );

    // Resolved invalid URL does not leak the secret URL in error message
    let bad_resolved_url = ntfy
        .resolve_with(|name| match name {
            "MELOETTA_NTFY_URL" => Some("ftp://secret.invalid/private-topic".into()),
            _ => None,
        })
        .unwrap_err();
    assert!(
        bad_resolved_url.contains("notifications.ntfy.url"),
        "{bad_resolved_url}"
    );
    assert!(
        !bad_resolved_url.contains("private-topic"),
        "{bad_resolved_url}"
    );

    // Custom events deduplicated, literal URL, custom timeout
    let custom = parse(
        "notifications:\n  ntfy:\n    url: https://ntfy.example/team/meloetta\n    events: [pr_published, ci_failed, attempt_failed, quota_wait, ci_failed, review_ready]\n    timeout_ms: 2500\n",
    )
    .unwrap()
    .settings;
    let custom_ntfy = custom.notifications.unwrap().ntfy.unwrap();
    assert_eq!(
        custom_ntfy.events,
        vec![
            NotificationKind::PrPublished,
            NotificationKind::CiFailed,
            NotificationKind::AttemptFailed,
            NotificationKind::QuotaWait,
            NotificationKind::ReviewReady,
        ]
    );
    assert_eq!(custom_ntfy.timeout_ms, 2_500);
    assert!(custom_ntfy.declared_env_vars().is_empty());

    // Invalid configurations rejected
    for invalid in [
        "notifications:\n  unknown_provider: {}\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    extra_field: true\n",
        "notifications:\n  ntfy:\n    timeout_ms: 5000\n",
        "notifications:\n  ntfy:\n    url: ''\n",
        "notifications:\n  ntfy:\n    url: '   '\n",
        "notifications:\n  ntfy:\n    url: null\n",
        "notifications:\n  ntfy:\n    url: 123\n",
        "notifications:\n  ntfy:\n    url: not-a-url\n",
        "notifications:\n  ntfy:\n    url: ftp://ntfy.example/topic\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/\n",
        "notifications:\n  ntfy:\n    url: $123BAD\n",
        "notifications:\n  ntfy:\n    url: $BAD-VAR\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    token: ''\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    token: $123BAD\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    events: [pr_published, unknown_event]\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    timeout_ms: 0\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    timeout_ms: -1\n",
        "notifications:\n  ntfy:\n    url: https://ntfy.example/topic\n    timeout_ms: fast\n",
    ] {
        assert!(parse(invalid).is_err(), "expected error for:\n{invalid}");
    }
}

#[test]
fn github_project_tracker_configuration_and_validation() {
    use meloetta::workflow::{OwnerType, Provider, TrackerKind};

    let valid = "\
---
tracker:
  kind: github_project
  provider:
    owner: monzey
    owner_type: user
    project_number: 3
    repository: monzey/rotom
    token: $TRACKER_TOKEN
    status_field: Status
    priority_field: Priority
    priority_values:
      Critique: 1
      Haute: 2
    custom_ext: true
  active_states: [Todo, In Progress]
  terminal_states: [Done, Cancelled]
  required_labels: []
workspace:
  root: /tmp/work
  source: /tmp/source
github_publish:
  base: main
  review:
    status: In Review
    workflow: ci.yml
  blocked:
    status: Blocked
    comment: true
---
Issue {{ issue.identifier }} -> {{ review_status }}
";
    let workflow = Workflow::parse(valid).unwrap();
    assert_eq!(workflow.settings.tracker.kind, TrackerKind::GitHubProject);
    assert_eq!(
        workflow.settings.tracker.active_states,
        vec!["todo", "in progress"]
    );
    assert_eq!(
        workflow.settings.tracker.terminal_states,
        vec!["done", "cancelled"]
    );
    assert!(workflow.settings.tracker.required_labels.is_empty());
    assert_eq!(workflow.settings.tracker.issue_repository(), "monzey/rotom");
    match &workflow.settings.tracker.provider {
        Provider::GitHubProject(provider) => {
            assert_eq!(provider.owner, "monzey");
            assert_eq!(provider.owner_type, Some(OwnerType::User));
            assert_eq!(provider.project_number, 3);
            assert_eq!(provider.repository, "monzey/rotom");
            assert_eq!(provider.status_field, "Status");
            assert_eq!(provider.priority_field.as_deref(), Some("Priority"));
            assert_eq!(provider.priority_values.get("critique"), Some(&1));
            assert_eq!(provider.priority_values.get("haute"), Some(&2));
            assert_eq!(provider.extra.get("custom_ext"), Some(&json!(true)));
        }
        _ => panic!("expected GitHubProject provider"),
    }
    let publish = workflow.settings.github_publish.as_ref().unwrap();
    let review = publish.review.as_ref().unwrap();
    assert_eq!(review.status.as_deref(), Some("In Review"));
    assert!(review.label.is_none());
    let blocked = publish.blocked.as_ref().unwrap();
    assert_eq!(blocked.status.as_deref(), Some("Blocked"));
    assert!(blocked.label.is_none());
    assert!(blocked.comment);

    // Defaults: status_field = "Status", required_labels omitted, owner_type omitted
    let minimal = "\
---
tracker:
  kind: github_project
  provider:
    owner: my-org
    project_number: 1
    repository: my-org/app
    token: $TRACKER_TOKEN
  active_states: [Ready]
  terminal_states: [Done]
workspace:
  root: /tmp/work
  source: /tmp/source
---
";
    let parsed = Workflow::parse(minimal).unwrap();
    match &parsed.settings.tracker.provider {
        Provider::GitHubProject(provider) => {
            assert_eq!(provider.owner_type, None);
            assert_eq!(provider.status_field, "Status");
            assert!(provider.priority_field.is_none());
            assert!(provider.priority_values.is_empty());
        }
        _ => panic!("expected GitHubProject provider"),
    }

    // Invalid configurations
    for (label, invalid) in [
        ("empty active_states", valid.replace("[Todo, In Progress]", "[]")),
        ("empty terminal_states", valid.replace("[Done, Cancelled]", "[]")),
        (
            "overlapping active and terminal",
            valid.replace("[Done, Cancelled]", "[Todo, Done]"),
        ),
        ("zero project_number", valid.replace("project_number: 3", "project_number: 0")),
        ("invalid owner", valid.replace("owner: monzey", "owner: bad/owner")),
        ("invalid repository", valid.replace("repository: monzey/rotom", "repository: rotom")),
        ("raw token", valid.replace("token: $TRACKER_TOKEN", "token: ghp_raw")),
        (
            "priority out of range",
            valid.replace("Critique: 1", "Critique: 5"),
        ),
        (
            "review.label rejected on github_project",
            valid.replace("    status: In Review\n", "    label: meloetta\n"),
        ),
        (
            "review.status in active_states",
            valid.replace("status: In Review", "status: Todo"),
        ),
        (
            "review.status in terminal_states",
            valid.replace("status: In Review", "status: Done"),
        ),
        (
            "blocked.label rejected on github_project",
            valid.replace("    status: Blocked\n", "    label: meloetta-blocked\n"),
        ),
        (
            "blocked.status in active_states",
            valid.replace("status: Blocked", "status: In Progress"),
        ),
        (
            "blocked.status in terminal_states",
            valid.replace("status: Blocked", "status: Done"),
        ),
        (
            "review.status rejected on github tracker",
            CONFIG.replace(
                "workspace:",
                "github_publish:\n  base: main\n  review:\n    status: In Review\n    workflow: ci.yml\nworkspace:",
            ),
        ),
        (
            "blocked.status rejected on github tracker",
            CONFIG.replace(
                "workspace:",
                "github_publish:\n  base: main\n  blocked:\n    status: Blocked\nworkspace:",
            ),
        ),
    ] {
        assert!(
            Workflow::parse(&invalid).is_err(),
            "expected error for case '{label}':\n{invalid}"
        );
    }
}

#[test]
fn github_assignee_is_an_optional_literal_login() {
    use meloetta::workflow::Provider;
    let project = CONFIG
        .replace(
            "kind: github",
            "kind: github_project\n  active_states: [Todo]\n  terminal_states: [Done]",
        )
        .replace(
            "provider:",
            "provider:\n    owner: test\n    project_number: 1",
        );
    for config in [CONFIG, &project] {
        let parse = |value: &str| {
            Workflow::parse(
                &config.replace("    token:", &format!("    assignee: {value}\n    token:")),
            )
        };
        for invalid in [
            "null", "false", "12", "[]", "' '", "'@alice'", "'a b'", "'$USER'",
        ] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
        let login = match parse("'  MonZey  '").unwrap().settings.tracker.provider {
            Provider::GitHub(p) => p.assignee,
            Provider::GitHubProject(p) => p.assignee,
        };
        assert_eq!(login.as_deref(), Some("monzey"));
    }
}

#[test]
fn automatic_review_requires_configured_agent_instructions_and_positive_bound() {
    let parse = |policy: &str| {
        Workflow::parse(&CONFIG.replace("workspace:",&format!("github_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\n    automatic: {{{policy}}}\nworkspace:")))
    };
    assert!(parse("agent: codex, instructions: audit, max_rounds: 2").is_ok());
    for policy in [
        "agent: claude, instructions: audit, max_rounds: 1",
        "agent: codex, instructions: ' ', max_rounds: 1",
        "agent: codex, instructions: audit, max_rounds: 0",
    ] {
        assert!(parse(policy).is_err());
    }
}

#[test]
fn automatic_review_fallback_follows_configured_distinct_agents() {
    use meloetta::workflow::AgentKind;
    let parse = |automatic: &str| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!(
                "agent:\n  kind: codex\n  fallback: [grok, antigravity]\ngithub_publish:\n  base: main\n  review:\n    label: meloetta\n    workflow: nix.yml\n    automatic:\n{automatic}workspace:"
            ),
        ))
    };
    let policy = parse(
        "      agent: codex\n      fallback: [grok, antigravity]\n      instructions: audit\n      max_rounds: 2\n",
    )
    .unwrap()
    .settings
    .github_publish
    .unwrap()
    .review
    .unwrap()
    .automatic
    .unwrap();
    assert_eq!(
        policy.preference().collect::<Vec<_>>(),
        vec![AgentKind::Codex, AgentKind::Grok, AgentKind::Antigravity]
    );
    assert!(parse("      agent: codex\n      instructions: audit\n      max_rounds: 2\n").is_ok());
    assert!(
        parse("      agent: codex\n      fallback: []\n      instructions: audit\n      max_rounds: 2\n")
            .is_ok()
    );
    let rejected = [
        (
            "unknown",
            "      agent: codex\n      fallback: [nope]\n      instructions: audit\n      max_rounds: 1\n",
            "unknown review.automatic.fallback",
        ),
        (
            "duplicate of the reviewer",
            "      agent: codex\n      fallback: [codex]\n      instructions: audit\n      max_rounds: 1\n",
            "must list distinct agents",
        ),
        (
            "duplicate inside the fallback",
            "      agent: grok\n      fallback: [antigravity, antigravity]\n      instructions: audit\n      max_rounds: 1\n",
            "must list distinct agents",
        ),
        (
            "not configured",
            "      agent: codex\n      fallback: [claude]\n      instructions: audit\n      max_rounds: 1\n",
            "agent.kind or agent.fallback",
        ),
    ];
    for (label, automatic, message) in rejected {
        match parse(automatic) {
            Err(error) => assert!(error.contains(message), "{label}: {error}"),
            Ok(_) => panic!("{label} was accepted"),
        }
    }
}

#[test]
fn reasoning_effort_is_optional_trimmed_and_strict_for_each_agent() {
    let parse =
        |extra: &str| Workflow::parse(&CONFIG.replace("workspace:", &format!("{extra}workspace:")));
    for agent in ["codex", "grok", "claude"] {
        let config = |value: &str| format!("{agent}:\n  reasoning_effort: {value}\n");
        for (extra, expected) in [
            (String::new(), None),
            (config("null"), None),
            (config("' high '"), Some("high")),
        ] {
            let settings = parse(&extra).unwrap().settings;
            for (name, effort) in [
                ("codex", settings.codex.reasoning_effort),
                ("grok", settings.grok.reasoning_effort),
                ("claude", settings.claude.reasoning_effort),
            ] {
                assert_eq!(
                    effort.as_deref(),
                    if name == agent { expected } else { None }
                );
            }
        }
        for invalid in [
            "''",
            "'  '",
            r#""low\nhigh""#,
            r#""high\r""#,
            "1",
            "true",
            "[low]",
            "{}",
        ] {
            assert!(parse(&config(invalid)).is_err(), "{agent}: {invalid}");
        }
    }
}
