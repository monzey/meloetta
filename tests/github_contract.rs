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
