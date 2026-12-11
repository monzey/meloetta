use meloetta::{
    adapters::github::GitHub,
    tracker::{Routing, Tracker},
};
use std::sync::LazyLock;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const ISSUE: &str = r#"{"id":11,"number":2,"title":"fixture","state":"open","body":"change","labels":[{"name":" MELOETTA "}]}"#;
const OPEN_BLOCKER: &str = r#"{"id":22,"number":4,"state":"open","repository_url":"https://api.github.com/repos/test/repo"}"#;
const OTHER_BLOCKER: &str = r#"{"id":33,"number":4,"state":"CLOSED","repository_url":"https://api.github.com/repos/other/project"}"#;
const CLOSED_ISSUE: &str =
    r#"{"id":12,"number":3,"title":"closed fixture","state":"closed","labels":[]}"#;

fn routing() -> Routing<'static> {
    static ACTIVE: LazyLock<[String; 1]> = LazyLock::new(|| ["open".into()]);
    static TERMINAL: LazyLock<[String; 1]> = LazyLock::new(|| ["closed".into()]);
    static LABELS: LazyLock<[String; 1]> = LazyLock::new(|| ["meloetta".into()]);
    Routing {
        active_states: &*ACTIVE,
        terminal_states: &*TERMINAL,
        required_labels: &*LABELS,
    }
}

async fn fixture(responses: Vec<String>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for response in responses {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(stream.read_u8().await.unwrap());
            }
            requests.push(String::from_utf8(request).unwrap());
            stream.write_all(response.as_bytes()).await.unwrap();
        }
        requests
    });
    (url, task)
}

fn response(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    )
}

#[tokio::test]
async fn paginates_normalizes_excludes_pull_requests_and_keeps_404_ambiguous() {
    let pr = ISSUE.replace("\"number\":2", "\"number\":3,\"pull_request\":{}");
    let (url, requests) = fixture(vec![
        response(
            "200 OK",
            "Link: </repos/test/repo/issues?page=2>; rel=\"next\"\r\n",
            &format!("[{ISSUE}]"),
        ),
        response("200 OK", "", "[]"),
        response("200 OK", "", &format!("[{pr}]")),
        response("404 Not Found", "", "{}"),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    let issues = tracker
        .issues_by_states(routing().active_states, routing())
        .await
        .unwrap();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].identifier, "GH-2");
    assert_eq!(issues[0].labels, ["meloetta"]);
    assert!(issues[0].blocked_by.is_empty());
    assert!(issues[0].dispatchable);
    assert!(tracker.refresh(&issues[0], routing()).await.is_err());
    let requests = requests.await.unwrap();
    assert!(requests[0].starts_with("GET /repos/test/repo/issues?state=open&per_page=100 "));
    assert!(
        requests[1]
            .starts_with("GET /repos/test/repo/issues/2/dependencies/blocked_by?per_page=100 ")
    );
    assert!(requests[2].starts_with("GET /repos/test/repo/issues?page=2 "));
    assert!(requests[3].starts_with("GET /repos/test/repo/issues/2 "));
}

#[tokio::test]
async fn lists_closed_issues_across_pages_without_routing_labels_or_pull_requests() {
    let second = CLOSED_ISSUE.replace("\"id\":12,\"number\":3", "\"id\":13,\"number\":4");
    let pr = CLOSED_ISSUE.replace(
        "\"id\":12,\"number\":3",
        "\"id\":14,\"number\":5,\"pull_request\":{}",
    );
    let (url, requests) = fixture(vec![
        response(
            "200 OK",
            "Link: </repos/test/repo/issues?state=closed&page=2>; rel=\"next\"\r\n",
            &format!("[{CLOSED_ISSUE}]"),
        ),
        response("200 OK", "", &format!("[{second},{pr},{ISSUE}]")),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();

    let issues = tracker
        .issues_by_states(routing().terminal_states, routing())
        .await
        .unwrap();
    assert_eq!(
        issues
            .iter()
            .map(|issue| issue.identifier.as_str())
            .collect::<Vec<_>>(),
        ["GH-3", "GH-4"]
    );
    assert!(issues.iter().all(|issue| issue.labels.is_empty()));
    let requests = requests.await.unwrap();
    assert!(requests[0].starts_with("GET /repos/test/repo/issues?state=closed&per_page=100 "));
    assert!(requests[1].starts_with("GET /repos/test/repo/issues?state=closed&page=2 "));
}

#[tokio::test]
async fn empty_state_list_skips_the_request() {
    let (url, requests) = fixture(vec![]).await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    assert!(
        tracker
            .issues_by_states(&[], routing())
            .await
            .unwrap()
            .is_empty()
    );
    assert!(requests.await.unwrap().is_empty());
}

#[tokio::test]
async fn rate_limit_prevents_immediate_next_request() {
    let (url, requests) = fixture(vec![response(
        "429 Too Many Requests",
        "Retry-After: 30\r\n",
        "{}",
    )])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    assert!(
        tracker
            .issues_by_states(routing().active_states, routing())
            .await
            .is_err()
    );
    assert_eq!(
        tracker
            .issues_by_states(routing().active_states, routing())
            .await
            .unwrap_err(),
        "GitHub rate limit still active"
    );
    assert_eq!(requests.await.unwrap().len(), 1);
}

#[tokio::test]
async fn incomplete_page_is_a_batch_error() {
    for (state, issue) in [("open", ISSUE), ("closed", CLOSED_ISSUE)] {
        let mut pages = vec![response(
            "200 OK",
            "Link: </repos/test/repo/issues?page=2>; rel=\"next\"\r\n",
            &format!("[{issue}]"),
        )];
        if state == "open" {
            pages.push(response("200 OK", "", "[]"));
        }
        pages.push(response("503 Service Unavailable", "", "{}"));
        let count = pages.len();
        let (url, requests) = fixture(pages).await;
        let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
        assert!(
            tracker
                .issues_by_states(&[state.into()], routing())
                .await
                .is_err()
        );
        assert_eq!(requests.await.unwrap().len(), count);
    }
}

#[tokio::test]
async fn blocked_issues_are_rechecked_and_only_routed_issues_read_dependencies() {
    let unlabelled = ISSUE.replace("\"id\":11,\"number\":2", "\"id\":12,\"number\":3");
    let routed = ISSUE.replace(
        "{\"name\":\" MELOETTA \"}",
        "{\"name\":\" MELOETTA \"},{\"name\":\"ready\"}",
    );
    let closed = OPEN_BLOCKER.replace("\"open\"", "\"closed\"");
    let (url, requests) = fixture(vec![
        response("200 OK", "", &format!("[{unlabelled},{routed}]")),
        response(
            "200 OK",
            "Link: <?page=2>; rel=\"next\"\r\n",
            &format!("[{OTHER_BLOCKER}]"),
        ),
        response("200 OK", "", &format!("[{OPEN_BLOCKER}]")),
        response("200 OK", "", &format!("[{unlabelled},{routed}]")),
        response("200 OK", "", &format!("[{OTHER_BLOCKER},{closed}]")),
        response("200 OK", "", &routed),
        response("200 OK", "", &format!("[{OPEN_BLOCKER}]")),
        response("200 OK", "", &routed),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    let labels = ["meloetta".into(), "ready".into()];
    let policy = Routing {
        required_labels: &labels,
        ..routing()
    };
    let mixed = tracker
        .issues_by_states(policy.active_states, policy)
        .await
        .unwrap();
    assert_eq!(mixed.len(), 2);
    assert!(mixed[0].blocked_by.is_empty());
    assert!(!mixed[1].dispatchable);
    let blockers = &mixed[1].blocked_by;
    assert_eq!(blockers.len(), 2);
    assert_eq!(blockers[0].id.as_deref(), Some("33"));
    assert_eq!(blockers[0].identifier.as_deref(), Some("other/project#4"));
    assert_eq!(blockers[0].state.as_deref(), Some("CLOSED"));
    assert_eq!(blockers[1].id.as_deref(), Some("22"));
    assert_eq!(blockers[1].identifier.as_deref(), Some("GH-4"));
    assert_eq!(blockers[1].state.as_deref(), Some("open"));

    let all_closed = tracker
        .issues_by_states(policy.active_states, policy)
        .await
        .unwrap();
    assert!(all_closed[1].dispatchable);
    assert_eq!(all_closed[1].blocked_by.len(), 2);
    let refreshed = tracker
        .refresh(&all_closed[1], policy)
        .await
        .unwrap()
        .unwrap();
    assert!(!refreshed.dispatchable);
    assert_eq!(refreshed.blocked_by[0].state.as_deref(), Some("open"));
    let new_labels = ["different".into()];
    let changed = Routing {
        required_labels: &new_labels,
        ..policy
    };
    assert!(
        tracker
            .refresh(&refreshed, changed)
            .await
            .unwrap()
            .unwrap()
            .blocked_by
            .is_empty()
    );

    let requests = requests.await.unwrap();
    assert!(
        requests[1]
            .starts_with("GET /repos/test/repo/issues/2/dependencies/blocked_by?per_page=100 ")
    );
    assert!(
        requests[2].starts_with("GET /repos/test/repo/issues/2/dependencies/blocked_by?page=2 ")
    );
    assert!(
        !requests
            .iter()
            .any(|request| request.contains("/issues/3/dependencies"))
    );
}

#[tokio::test]
async fn a_dependency_error_invalidates_the_batch_and_the_next_poll_can_recover() {
    let second = ISSUE.replace("\"id\":11,\"number\":2", "\"id\":12,\"number\":3");
    let (url, requests) = fixture(vec![
        response("200 OK", "", &format!("[{ISSUE},{second}]")),
        response("200 OK", "", "[]"),
        response(
            "200 OK",
            "Link: <?page=2>; rel=\"next\"\r\n",
            &format!("[{OTHER_BLOCKER}]"),
        ),
        response("501 Not Implemented", "", "{}"),
        response("200 OK", "", &format!("[{ISSUE}]")),
        response("200 OK", "", "[]"),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    let policy = routing();
    assert!(
        tracker
            .issues_by_states(policy.active_states, policy)
            .await
            .unwrap_err()
            .contains("501")
    );
    assert!(
        tracker
            .issues_by_states(policy.active_states, policy)
            .await
            .unwrap()[0]
            .dispatchable
    );
    assert_eq!(requests.await.unwrap().len(), 6);
}

#[tokio::test]
async fn only_an_explicit_unsupported_first_page_allows_legacy_dispatch() {
    for (status, headers, supported_for_dispatch) in [
        ("501 Not Implemented", "", true),
        ("501 Not Implemented", "Retry-After: 30\r\n", false),
        ("404 Not Found", "", false),
        ("503 Service Unavailable", "", false),
        ("200 OK", "", false), // The body is not a dependency list.
    ] {
        let (url, requests) = fixture(vec![
            response("200 OK", "", &format!("[{ISSUE}]")),
            response(status, headers, "{}"),
        ])
        .await;
        let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
        let policy = routing();
        let result = tracker.issues_by_states(policy.active_states, policy).await;
        if supported_for_dispatch {
            let issues = result.unwrap();
            assert!(issues[0].dispatchable);
            assert!(issues[0].blocked_by.is_empty());
        } else {
            assert!(result.is_err(), "{status}");
        }
        assert_eq!(requests.await.unwrap().len(), 2);
    }
}

#[tokio::test]
async fn dependency_rate_limit_blocks_the_next_poll_even_if_labels_change() {
    let (url, requests) = fixture(vec![
        response("200 OK", "", &format!("[{ISSUE}]")),
        response("429 Too Many Requests", "Retry-After: 30\r\n", "{}"),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    let policy = routing();
    assert!(
        tracker
            .issues_by_states(policy.active_states, policy)
            .await
            .unwrap_err()
            .contains("429")
    );
    let labels = ["other-label".into()];
    let changed = Routing {
        required_labels: &labels,
        ..policy
    };
    assert_eq!(
        tracker
            .issues_by_states(changed.active_states, changed)
            .await
            .unwrap_err(),
        "GitHub rate limit still active"
    );
    assert_eq!(requests.await.unwrap().len(), 2);
}

#[tokio::test]
async fn antigravity_publication_command_recovers_diagnostics_without_credentials() {
    use meloetta::{
        adapters::{antigravity::Antigravity, github::publish::Publisher},
        agent::{Agent, Outcome, Run, SessionEvent},
        tracker::Ticket,
        workflow::AntigravitySettings,
    };
    use serde_json::{Value, json};
    use std::{fs, os::unix::fs::PermissionsExt, process::Command, time::Duration};
    use tokio::{
        sync::{mpsc, watch},
        time::timeout,
    };

    const TEST: &str = "antigravity_publication_command_recovers_diagnostics_without_credentials";
    if std::env::var_os("MELOETTA_PUBLICATION_TEST_CHILD").is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env("MELOETTA_PUBLICATION_TEST_CHILD", "1")
            .env("MELOETTA_GITHUB_TOKEN", "test-read-token")
            .env("MELOETTA_GITHUB_PUBLISH_TOKEN", "test-write-token")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("fake agy");
    fs::write(
        &executable,
        include_str!("fixtures/fake_antigravity_publish.sh"),
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(dir.path().join("helper"), env!("CARGO_BIN_EXE_meloetta")).unwrap();
    let agent = Antigravity::new(
        &AntigravitySettings {
            executable,
            ..Default::default()
        },
        "MELOETTA_GITHUB_TOKEN",
    )
    .unwrap()
    .with_publisher(
        Publisher::new(
            "test/project",
            "main",
            "test-write-token".into(),
            "test-read-token",
        )
        .unwrap(),
    );
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(
        Run {
            agent_kind: meloetta::workflow::AgentKind::Antigravity,
            key: 1,
            ticket: Ticket {
                id: "321".into(),
                identifier: "GH-12".into(),
                state: "open".into(),
                native_ref: Some(json!({"number":12})),
                ..Ticket::default()
            },
            cwd: dir.path().canonicalize().unwrap(),
            prompt: "Check the publication diagnostic.".into(),
            max_turns: 1,
        },
        cancel,
        events,
    ));
    let outcome = timeout(Duration::from_secs(10), async {
        while let Some(event) = receiver.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                reply.send(Ok(())).unwrap();
            }
        }
        session.await.unwrap()
    })
    .await
    .unwrap();
    assert_eq!(
        outcome,
        Outcome::Transient("antigravity_publication_pending")
    );
    let reply: Value =
        serde_json::from_slice(&fs::read(dir.path().join("reply")).unwrap()).unwrap();
    assert_eq!(reply["success"], false);
    assert_eq!(
        reply["text"],
        "request: commit must be a full lowercase SHA"
    );
    let socket = fs::read_to_string(dir.path().join("socket")).unwrap();
    assert!(!std::path::Path::new(socket.trim()).exists());
}

#[tokio::test]
async fn grok_runs_the_publication_helper_over_its_isolated_channel() {
    use meloetta::{
        adapters::{github::publish::Publisher, grok::Grok},
        agent::{Agent, Outcome, Run, SessionEvent},
        tracker::Ticket,
        workflow::{AgentKind, GrokSettings},
    };
    use serde_json::{Value, json};
    use std::{fs, os::unix::fs::PermissionsExt};
    use tokio::{
        sync::{mpsc, watch},
        time::{Duration, timeout},
    };

    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("fake grok");
    fs::write(&executable, include_str!("fixtures/fake_grok_publish.sh")).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(dir.path().join("helper"), env!("CARGO_BIN_EXE_meloetta")).unwrap();
    let agent = Grok::new(
        &GrokSettings {
            executable,
            ..Default::default()
        },
        "MELOETTA_GITHUB_TOKEN",
    )
    .unwrap()
    .with_publisher(
        Publisher::new(
            "test/project",
            "main",
            "test-write-token".into(),
            "test-read-token",
        )
        .unwrap(),
    );
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(
        Run {
            agent_kind: AgentKind::Grok,
            key: 1,
            ticket: Ticket {
                id: "321".into(),
                identifier: "GH-12".into(),
                state: "open".into(),
                native_ref: Some(json!({"number":12})),
                ..Ticket::default()
            },
            cwd: dir.path().canonicalize().unwrap(),
            prompt: "Check the Grok publication diagnostic.".into(),
            max_turns: 1,
        },
        cancel,
        events,
    ));
    let outcome = timeout(Duration::from_secs(10), async {
        while let Some(event) = receiver.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                reply.send(Ok(())).unwrap();
            }
        }
        session.await.unwrap()
    })
    .await
    .unwrap();
    assert_eq!(outcome, Outcome::Transient("grok_publication_pending"));
    let reply: Value =
        serde_json::from_slice(&fs::read(dir.path().join("reply")).unwrap()).unwrap();
    assert_eq!(reply["success"], false);
    assert_eq!(
        reply["text"],
        "request: commit must be a full lowercase SHA"
    );
    let socket = fs::read_to_string(dir.path().join("socket")).unwrap();
    assert!(!std::path::Path::new(socket.trim()).exists());
}
