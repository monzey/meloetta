use meloetta::{adapters::github::GitHub, tracker::Tracker};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const ISSUE: &str = r#"{"id":11,"number":2,"title":"fixture","state":"open","body":"change","labels":[{"name":" MELOETTA "}]}"#;
const CLOSED_ISSUE: &str =
    r#"{"id":12,"number":3,"title":"closed fixture","state":"closed","labels":[]}"#;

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
        response("200 OK", "", &format!("[{pr}]")),
        response("404 Not Found", "", "{}"),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    let issues = tracker.issues_by_states(&["open".into()]).await.unwrap();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].identifier, "GH-2");
    assert_eq!(issues[0].labels, ["meloetta"]);
    assert!(tracker.refresh(&issues[0]).await.is_err());
    let requests = requests.await.unwrap();
    assert!(requests[0].starts_with("GET /repos/test/repo/issues?state=open&per_page=100 "));
    assert!(requests[1].starts_with("GET /repos/test/repo/issues?page=2 "));
    assert!(requests[2].starts_with("GET /repos/test/repo/issues/2 "));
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

    let issues = tracker.issues_by_states(&["closed".into()]).await.unwrap();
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
    assert!(tracker.issues_by_states(&[]).await.unwrap().is_empty());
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
    assert!(tracker.issues_by_states(&["open".into()]).await.is_err());
    assert_eq!(
        tracker
            .issues_by_states(&["open".into()])
            .await
            .unwrap_err(),
        "GitHub rate limit still active"
    );
    assert_eq!(requests.await.unwrap().len(), 1);
}

#[tokio::test]
async fn incomplete_page_is_a_batch_error() {
    for (state, issue) in [("open", ISSUE), ("closed", CLOSED_ISSUE)] {
        let (url, requests) = fixture(vec![
            response(
                "200 OK",
                "Link: </repos/test/repo/issues?page=2>; rel=\"next\"\r\n",
                &format!("[{issue}]"),
            ),
            response("503 Service Unavailable", "", "{}"),
        ])
        .await;
        let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
        assert!(tracker.issues_by_states(&[state.into()]).await.is_err());
        assert_eq!(requests.await.unwrap().len(), 2);
    }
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
        "request: expected a full commit SHA and nonempty summary and checks within the tool limits"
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
        "request: expected a full commit SHA and nonempty summary and checks within the tool limits"
    );
    let socket = fs::read_to_string(dir.path().join("socket")).unwrap();
    assert!(!std::path::Path::new(socket.trim()).exists());
}
