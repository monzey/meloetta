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
