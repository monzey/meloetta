use meloetta::{tracker::Ticket, workflow::Workflow};

const CONFIG: &str = "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $TRACKER_TOKEN\n  required_labels: [Meloetta]\nworkspace:\n  root: /tmp/copies\n  source: /tmp/source\n---\n";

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
fn missing_invalid_and_out_of_profile_workflows_fail() {
    assert!(Workflow::load(std::path::Path::new("/nonexistent/meloetta-test")).is_err());
    assert!(Workflow::parse("---\n- invalid\n---").is_err());
    assert!(Workflow::parse(&CONFIG.replace("workspace:", "hooks: {}\nworkspace:")).is_err());
    assert!(Workflow::parse(&CONFIG.replace("$TRACKER_TOKEN", "literal")).is_err());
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
fn publish_instructions_are_opt_in() {
    let content = include_str!("../WORKFLOW.md");
    let (_, template) = content.split_once("\n---\n").unwrap();
    let ticket = Ticket {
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
    assert!(!render(&format!("{CONFIG}{template}")).contains("`github_publish`"));
    let enabled = CONFIG.replace(
        "workspace:",
        "github_publish:\n  base: release/stable\nworkspace:",
    );
    let prompt = render(&format!("{enabled}{template}"));
    assert!(prompt.contains("`github_publish`"));
    assert!(prompt.contains("release/stable"));
    assert!(!prompt.contains("MELOETTA_GITHUB_PUBLISH_TOKEN"));
}

#[test]
fn validation_requires_an_absolute_runner_and_positive_timeout() {
    let template = include_str!("../WORKFLOW.md")
        .split_once("\n---\n")
        .unwrap()
        .1;
    let parse = |command: &str, timeout: u64| {
        Workflow::parse(&CONFIG.replace(
            "workspace:",
            &format!("validation:\n  command: {command}\n  timeout_ms: {timeout}\nworkspace:"),
        ))
    };
    for (command, timeout) in [("[]", 1), ("[cargo]", 1), ("[/bin/runner]", 0)] {
        assert!(parse(command, timeout).is_err());
    }
    let ticket = Ticket {
        description: Some("Changement vérifiable".into()),
        ..Ticket::default()
    };
    let config = CONFIG.replace(
        "workspace:",
        "validation:\n  command: [/bin/runner, private-argument]\nworkspace:",
    );
    let render = |source: &str| {
        Workflow::parse(&format!("{source}{template}"))
            .unwrap()
            .render(&ticket, None)
            .unwrap()
    };
    assert!(!render(CONFIG).contains("`validate_ticket`"));
    let prompt = render(&config);
    assert!(prompt.contains("`validate_ticket`"));
    assert!(!prompt.contains("private-argument"));
}
