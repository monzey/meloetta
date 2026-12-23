#[path = "github_contract/project.rs"]
mod project;

use meloetta::{
    adapters::github::GitHub,
    agent::TurnDecision,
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
async fn idle_drain_exits_via_signal_without_dashboard_and_via_http() {
    use serde_json::{Value, json};
    use std::{process::Stdio, time::Duration};
    use tokio::{
        io::{AsyncBufReadExt, BufReader},
        process::Command,
        time::timeout,
    };

    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    std::fs::create_dir(&source).unwrap();
    for args in [
        &["init", "-q"][..],
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            "fixture",
        ][..],
    ] {
        assert!(
            Command::new("git")
                .current_dir(&source)
                .args(args)
                .status()
                .await
                .unwrap()
                .success()
        );
    }
    std::fs::write(temp.path().join("WORKFLOW.md"),
        "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $MELOETTA_DRAIN_TEST_TOKEN\n  required_labels: [test]\nworkspace:\n  root: copies\n  source: source\n---\n"
    ).unwrap();

    for use_http in [false, true] {
        // Keep the startup tracker request local and pending until the drain cancels it.
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_url = format!("http://{}", proxy.local_addr().unwrap());
        let mut command = Command::new(env!("CARGO_BIN_EXE_meloetta"));
        command
            .current_dir(temp.path())
            .env("MELOETTA_DRAIN_TEST_TOKEN", "fixture-token")
            .env("HTTPS_PROXY", &proxy_url)
            .env("https_proxy", &proxy_url)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .kill_on_drop(true)
            .stderr(Stdio::piped());
        if use_http {
            command.args(["--port", "0"]);
        }
        let mut child = command.spawn().unwrap();
        let mut logs = BufReader::new(child.stderr.take().unwrap()).lines();

        timeout(Duration::from_secs(8), async {
            let _tracker_connection = if use_http {
                let url = loop {
                    let line = logs
                        .next_line()
                        .await
                        .unwrap()
                        .expect("Meloetta exited before opening HTTP");
                    let entry: Value = serde_json::from_str(&line).unwrap();
                    if entry["fields"]["event"] == "dashboard_listening" {
                        break entry["fields"]["url"].as_str().unwrap().to_owned();
                    }
                };
                let response = reqwest::Client::builder()
                    .no_proxy()
                    .build()
                    .unwrap()
                    .post(format!("{url}/api/v1/drain"))
                    .send()
                    .await
                    .unwrap();
                assert_eq!(response.status(), 202);
                assert_eq!(
                    response.json::<Value>().await.unwrap(),
                    json!({"draining": true, "active_attempts": 0})
                );
                None
            } else {
                let (connection, _) = proxy.accept().await.unwrap();
                let pid = child.id().unwrap().try_into().unwrap();
                // The startup tracker request starts after the signal listeners are installed.
                assert_eq!(unsafe { libc::kill(pid, libc::SIGUSR1) }, 0);
                Some(connection)
            };
            assert!(child.wait().await.unwrap().success());
            let mut drain_events = Vec::new();
            while let Some(line) = logs.next_line().await.unwrap() {
                let entry: Value = serde_json::from_str(&line).unwrap();
                if let Some(event) = entry["fields"]["event"]
                    .as_str()
                    .filter(|event| event.starts_with("drain_"))
                {
                    drain_events.push(event.to_owned());
                }
            }
            assert_eq!(drain_events, ["drain_requested", "drain_completed"]);
        })
        .await
        .expect("Meloetta did not complete the idle drain");
    }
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
    use std::{fs, os::unix::fs::symlink, process::Command, time::Duration};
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
    symlink(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fake_antigravity_publish.sh"
        ),
        &executable,
    )
    .unwrap();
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
            prepared: Default::default(),
            review_target: None,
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
            secrets: Default::default(),
        },
        cancel,
        events,
    ));
    let outcome = timeout(Duration::from_secs(10), async {
        while let Some(event) = receiver.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                reply.send(Ok(TurnDecision::Continue)).unwrap();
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
    use std::{fs, os::unix::fs::symlink};
    use tokio::{
        sync::{mpsc, watch},
        time::{Duration, timeout},
    };

    let dir = tempfile::tempdir().unwrap();
    let executable = dir.path().join("fake grok");
    symlink(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fake_grok_publish.sh"
        ),
        &executable,
    )
    .unwrap();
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
            prepared: Default::default(),
            review_target: None,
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
            secrets: Default::default(),
        },
        cancel,
        events,
    ));
    let outcome = timeout(Duration::from_secs(10), async {
        while let Some(event) = receiver.recv().await {
            if let SessionEvent::TurnCompleted { reply, .. } = event {
                reply.send(Ok(TurnDecision::Continue)).unwrap();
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

async fn fixture_with_bodies(
    responses: Vec<String>,
) -> (String, tokio::task::JoinHandle<Vec<(String, String)>>) {
    fixture_with_bodies_at("127.0.0.1:0", responses).await
}

async fn fixture_with_bodies_at(
    address: &str,
    responses: Vec<String>,
) -> (String, tokio::task::JoinHandle<Vec<(String, String)>>) {
    let listener = TcpListener::bind(address).await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for response in responses {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut raw = Vec::new();
            while !raw.ends_with(b"\r\n\r\n") {
                raw.push(stream.read_u8().await.unwrap());
            }
            let headers = String::from_utf8(raw).unwrap();
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            let mut body = vec![0u8; content_length];
            if content_length > 0 {
                stream.read_exact(&mut body).await.unwrap();
            }
            requests.push((headers, String::from_utf8(body).unwrap()));
            stream.write_all(response.as_bytes()).await.unwrap();
        }
        requests
    });
    (url, task)
}

#[tokio::test]
async fn review_feedback_downloads_bounded_logs_without_forwarding_authorization() {
    review_ci_http_contract(response("404 Not Found", "", "{}")).await;
}

#[tokio::test]
async fn review_feedback_rejects_an_oversized_log_without_a_content_length() {
    let oversized = "x".repeat(2 * 1024 * 1024 + 1);
    review_ci_http_contract(format!(
        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n{:X}\r\n{oversized}\r\n0\r\n\r\n",
        oversized.len()
    )).await;
}

async fn review_ci_http_contract(unavailable_storage_response: String) {
    use meloetta::{
        adapters::github::publish::Publisher, tracker::Ticket, workflow::GitHubReviewSettings,
    };
    use serde_json::{Value, json};

    let commit = "a".repeat(40);
    let repo = json!({"full_name": "test/repo"});
    let pull = json!({
        "number": 27, "state": "open", "draft": true,
        "base": {"ref": "main", "repo": repo},
        "head": {"ref": "meloetta/GH-2", "sha": commit, "repo": repo}
    });
    let page = |connection: &str, nodes: Value| {
        let scope = json!({
            "number": 27, "state": "OPEN", "headRefName": "meloetta/GH-2", "baseRefName": "main",
            "repository": {"nameWithOwner": "test/repo"}, "headRepository": {"nameWithOwner": "test/repo"},
            connection: {"nodes": nodes, "pageInfo": {"hasNextPage": false}}
        });
        response(
            "200 OK",
            "",
            &json!({"data":{"repository":{"pullRequest":scope}}}).to_string(),
        )
    };
    let run = json!({"workflow_runs": [{
        "id": 50, "event": "pull_request", "status": "completed", "conclusion": "failure",
        "head_repository": {"full_name": "test/repo"},
        "head_sha": commit, "head_branch": "meloetta/GH-2", "pull_requests": [{"number": 27}]
    }]});
    let jobs = json!({"jobs": [
        {"id": 10, "name": "build", "conclusion": "failure", "steps": [
            {"name": "setup", "conclusion": "success"}, {"name": "test", "conclusion": "failure"}
        ]},
        {"id": 11, "name": "lint", "conclusion": "failure"},
        {"id": 12, "name": "package", "conclusion": "timed_out"}
    ]});
    let raw = format!(
        "{}\x1b[31mERROR {} fixture-publish-sensitive fixture-track\x1b[0ming-sensitive\x1b[0m\n",
        "early line\n".repeat(50),
        "é".repeat(2200)
    );
    let (storage, storage_requests) = fixture_with_bodies_at("127.0.0.2:0", vec![
        format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{raw}", raw.len()),
        unavailable_storage_response,
    ]).await;
    let redirect = |path| {
        response(
            "302 Found",
            &format!("Location: {storage}{path}?sig=fixture-signature\r\n"),
            "",
        )
    };
    let (url, api_requests) = fixture_with_bodies(vec![
        response("200 OK", "", &repo.to_string()),
        response("200 OK", "", r#"{"name":"main"}"#),
        response("200 OK", "", &json!([pull]).to_string()),
        response("200 OK", "", &pull.to_string()),
        page("reviews", json!([])),
        page(
            "comments",
            json!([{"body": "Le commentaire reste disponible"}]),
        ),
        page("reviewThreads", json!([])),
        response("200 OK", "", &run.to_string()),
        response("200 OK", "", &jobs.to_string()),
        redirect("current"),
        response("403 Forbidden", "", "{}"),
        redirect("expired"),
    ])
    .await;
    let publisher = Publisher::with_api(
        &url,
        "test/repo",
        "main",
        "fixture-publish-sensitive".into(),
        "fixture-tracking-sensitive",
    )
    .unwrap()
    .with_review(GitHubReviewSettings {
        automatic: None,
        label: Some("meloetta".into()),
        status: None,
        workflow: "nix.yml".into(),
    });
    let ticket = Ticket {
        identifier: "GH-2".into(),
        native_ref: Some(json!({"number": 2})),
        ..Ticket::default()
    };

    let feedback = publisher
        .feedback(&ticket, &json!({}), |_| {})
        .await
        .unwrap();
    assert!(!feedback.contains("fixture-publish-sensitive"));
    assert!(!feedback.contains("fixture-tracking-sensitive"));
    assert!(!feedback.contains("fixture-signature"));
    let feedback: Value = serde_json::from_str(&feedback).unwrap();
    assert_eq!(
        feedback["pull_request"],
        "https://github.com/test/repo/pull/27"
    );
    assert_eq!(
        feedback["comments"][0]["body"],
        "Le commentaire reste disponible"
    );
    let ci = &feedback["ci"];
    assert_eq!(ci["status"], "failed");
    assert_eq!(
        ci["run_url"],
        "https://github.com/test/repo/actions/runs/50"
    );
    let jobs = ci["failed_jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 3);
    assert_eq!(jobs[0]["name"], "build");
    assert_eq!(jobs[0]["step"], "test");
    assert_eq!(
        jobs[0]["url"],
        "https://github.com/test/repo/actions/runs/50/job/10"
    );
    assert_eq!(jobs[0]["log"]["status"], "available");
    assert_eq!(jobs[0]["log"]["truncated"], true);
    let excerpt = jobs[0]["log"]["excerpt"].as_str().unwrap();
    assert!(excerpt.len() <= 4096);
    assert!(!excerpt.contains("\x1b"));
    assert!(!excerpt.contains("early line"));
    assert!(excerpt.ends_with("[REDACTED] [REDACTED]"));
    assert_eq!(jobs[1]["log"], json!({"status": "unavailable"}));
    assert_eq!(jobs[2]["log"], json!({"status": "unavailable"}));

    let api_requests = api_requests.await.unwrap();
    assert!(
        api_requests[9]
            .0
            .starts_with("GET /repos/test/repo/actions/jobs/10/logs ")
    );
    assert!(
        api_requests[9]
            .0
            .to_ascii_lowercase()
            .contains("authorization: bearer fixture-publish-sensitive")
    );
    let storage_requests = storage_requests.await.unwrap();
    assert!(
        storage_requests[0]
            .0
            .starts_with("GET /current?sig=fixture-signature ")
    );
    assert!(
        storage_requests[1]
            .0
            .starts_with("GET /expired?sig=fixture-signature ")
    );
    for (headers, _) in storage_requests {
        let headers = headers.to_ascii_lowercase();
        assert!(!headers.contains("authorization:"));
        assert!(!headers.contains("fixture-publish-sensitive"));
    }
}

#[tokio::test]
async fn blocked_report_contract_labels_deduplicates_comments_and_respects_errors() {
    use meloetta::{
        adapters::github::publish::Publisher,
        agent::BlockedReport,
        tracker::Ticket,
        workflow::{AgentKind, GitHubBlockedSettings},
    };
    use serde_json::{Value, json};

    let ticket = Ticket {
        id: "11".into(),
        identifier: "GH-2".into(),
        title: "fixture".into(),
        state: "open".into(),
        labels: vec!["meloetta".into()],
        native_ref: Some(json!({"number": 2})),
        ..Ticket::default()
    };
    let report = BlockedReport {
        agent_kind: Some(AgentKind::Antigravity),
        reason: "antigravity_permission_denied".into(),
        excerpt: Some("Authorization: Bearer topsecret refused".into()),
    };

    // Unconfigured publisher emits zero HTTP requests.
    let (url, requests) = fixture_with_bodies(vec![]).await;
    let noop = Publisher::with_api(
        &url,
        "test/repo",
        "main",
        "publish-token".into(),
        "read-token",
    )
    .unwrap();
    noop.report_blocked(&ticket, &report).await.unwrap();
    assert!(requests.await.unwrap().is_empty());

    // First report adds the configured label and posts one sanitized comment; second report deduplicates both.
    let existing_comment = json!([{
        "id": 99,
        "body": "<!-- meloetta:blocked reason=antigravity_permission_denied -->\ndéjà signalé"
    }])
    .to_string();
    let labeled_issue = ISSUE.replace(
        r#"[{"name":" MELOETTA "}]"#,
        r#"[{"name":"meloetta"},{"name":"meloetta-blocked"}]"#,
    );
    let (url, requests) = fixture_with_bodies(vec![
        response("200 OK", "", ISSUE),
        response(
            "200 OK",
            "",
            r#"[{"name":"meloetta"},{"name":"meloetta-blocked"}]"#,
        ),
        response("200 OK", "", "[]"),
        response("201 Created", "", r#"{"id":99,"body":"ok"}"#),
        response("200 OK", "", &labeled_issue),
        response("200 OK", "", &existing_comment),
    ])
    .await;
    let publisher = Publisher::with_api(
        &url,
        "test/repo",
        "main",
        "publish-token".into(),
        "read-token",
    )
    .unwrap()
    .with_blocked(GitHubBlockedSettings {
        label: Some("meloetta-blocked".into()),
        status: None,
        comment: true,
    });

    publisher.report_blocked(&ticket, &report).await.unwrap();
    publisher.report_blocked(&ticket, &report).await.unwrap();

    let requests = requests.await.unwrap();
    assert_eq!(requests.len(), 6);
    assert!(requests[0].0.starts_with("GET /repos/test/repo/issues/2 "));
    assert!(
        requests[0]
            .0
            .to_ascii_lowercase()
            .contains("authorization: bearer publish-token")
    );
    assert!(
        requests[1]
            .0
            .starts_with("POST /repos/test/repo/issues/2/labels ")
    );
    assert_eq!(
        serde_json::from_str::<Value>(&requests[1].1).unwrap(),
        json!({"labels": ["meloetta-blocked"]})
    );
    assert!(
        requests[2]
            .0
            .starts_with("GET /repos/test/repo/issues/2/comments?per_page=100&page=1 ")
    );
    assert!(
        requests[3]
            .0
            .starts_with("POST /repos/test/repo/issues/2/comments ")
    );
    let posted: Value = serde_json::from_str(&requests[3].1).unwrap();
    let body = posted["body"].as_str().unwrap();
    assert!(body.contains("<!-- meloetta:blocked reason=antigravity_permission_denied -->"));
    assert!(body.contains("Antigravity (`antigravity`)"));
    assert!(body.contains("Bearer [REDACTED]"));
    assert!(!body.contains("topsecret"));
    // Second call skips POST /labels and POST /comments.
    assert!(requests[4].0.starts_with("GET /repos/test/repo/issues/2 "));
    assert!(
        requests[5]
            .0
            .starts_with("GET /repos/test/repo/issues/2/comments?per_page=100&page=1 ")
    );

    // HTTP 429 rate limit surfaces an error and blocks immediate retry.
    let (url, requests) = fixture_with_bodies(vec![response(
        "429 Too Many Requests",
        "Retry-After: 30\r\n",
        "{}",
    )])
    .await;
    let limited = Publisher::with_api(
        &url,
        "test/repo",
        "main",
        "publish-token".into(),
        "read-token",
    )
    .unwrap()
    .with_blocked(GitHubBlockedSettings {
        label: Some("meloetta-blocked".into()),
        status: None,
        comment: true,
    });
    assert!(
        limited
            .report_blocked(&ticket, &report)
            .await
            .unwrap_err()
            .contains("429")
    );
    assert!(
        limited
            .report_blocked(&ticket, &report)
            .await
            .unwrap_err()
            .contains("rate limit")
    );
    assert_eq!(requests.await.unwrap().len(), 1);
}

#[tokio::test]
async fn claude_runs_the_agent_tool_over_its_isolated_channel() {
    use meloetta::{
        adapters::{claude::Claude, github::publish::Publisher},
        agent::{Agent, Outcome, Run, SessionEvent},
        tracker::Ticket,
        workflow::{AgentKind, ClaudeSettings, GitHubReviewSettings},
    };
    use serde_json::Value;
    use std::{fs, path::PathBuf};
    use tokio::{
        sync::{mpsc, watch},
        time::{Duration, timeout},
    };

    let dir = tempfile::tempdir().unwrap();
    let executable =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_claude.sh");
    fs::write(dir.path().join("scenario.txt"), "publish").unwrap();
    fs::write(dir.path().join("helper"), env!("CARGO_BIN_EXE_meloetta")).unwrap();
    let agent = Claude::new(
        &ClaudeSettings {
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
        .unwrap()
        .with_review(GitHubReviewSettings {
            automatic: None,
            label: Some("meloetta".into()),
            status: None,
            workflow: "nix.yml".into(),
        }),
    );
    let (_stop, cancel) = watch::channel(false);
    let (events, mut receiver) = mpsc::unbounded_channel();
    let session = tokio::spawn(agent.run(
        Run {
            prepared: Default::default(),
            review_target: None,
            agent_kind: AgentKind::Claude,
            key: 1,
            ticket: Ticket {
                id: "321".into(),
                identifier: "GH-12".into(),
                state: "open".into(),
                native_ref: Some(serde_json::json!({"number":12})),
                ..Ticket::default()
            },
            cwd: dir.path().canonicalize().unwrap(),
            prompt: "Check publication via Claude.".into(),
            max_turns: 1,
            secrets: Default::default(),
        },
        cancel,
        events,
    ));
    let outcome = timeout(Duration::from_secs(10), async {
        while let Some(event) = receiver.recv().await {
            match event {
                SessionEvent::TurnCompleted { reply, .. } => {
                    reply.send(Ok(TurnDecision::Continue)).unwrap()
                }
                SessionEvent::HandoffStarted { ready, .. } => ready.send(()).unwrap(),
                _ => {}
            }
        }
        session.await.unwrap()
    })
    .await
    .unwrap();
    assert_eq!(outcome, Outcome::Transient("review_handoff_pending"));
    let prompt = fs::read_to_string(dir.path().join("prompt.txt")).unwrap();
    for (file, tool, diagnostic) in [
        (
            "feedback",
            "github_review_feedback",
            "request: review feedback expects an empty object",
        ),
        (
            "reply",
            "github_publish",
            "request: commit must be a full lowercase SHA",
        ),
        (
            "handoff",
            "github_handoff",
            "workspace: requested commit is not the current HEAD",
        ),
    ] {
        assert!(prompt.contains(tool));
        let reply: Value =
            serde_json::from_slice(&fs::read(dir.path().join(file)).unwrap()).unwrap();
        assert_eq!(reply["success"], false, "{tool}");
        assert_eq!(reply["text"], diagnostic, "{tool}");
    }
    let socket = fs::read_to_string(dir.path().join("socket")).unwrap();
    assert!(!std::path::Path::new(socket.trim()).exists());
}

#[tokio::test]
async fn assignee_refresh_keeps_visible_issues_and_rechecks_blockers() {
    let mut issue: serde_json::Value = serde_json::from_str(ISSUE).unwrap();
    issue["assignees"] = serde_json::json!([{"login":"alice"},{"login":"MonZey"}]);
    let (url, requests) = fixture(vec![
        response("200 OK", "", ISSUE),
        response("200 OK", "", &issue.to_string()),
        response("200 OK", "", &format!("[{OPEN_BLOCKER}]")),
        response("200 OK", "", &issue.to_string()),
        response("200 OK", "", "[]"),
        response("200 OK", "", ISSUE),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into())
        .unwrap()
        .with_assignee(Some("monzey".into()));
    let ticket = tracker
        .issue_by_identifier("GH-2", routing())
        .await
        .unwrap()
        .unwrap();
    assert!(!ticket.dispatchable);
    let blocked = tracker.refresh(&ticket, routing()).await.unwrap().unwrap();
    assert!(!blocked.dispatchable);
    assert_eq!(blocked.blocked_by.len(), 1);
    let assigned = tracker.refresh(&ticket, routing()).await.unwrap().unwrap();
    assert!(assigned.dispatchable);
    let removed = tracker
        .refresh(&assigned, routing())
        .await
        .unwrap()
        .unwrap();
    assert!(!removed.dispatchable);
    assert_eq!(requests.await.unwrap().len(), 6);
}
