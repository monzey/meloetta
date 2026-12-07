use meloetta::{adapters::github::GitHub, tracker::Tracker};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const ISSUE: &str = r#"{"id":11,"number":2,"title":"fixture","state":"open","body":"change","labels":[{"name":" MELOETTA "}]}"#;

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
    let issues = tracker.candidates().await.unwrap();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].identifier, "GH-2");
    assert_eq!(issues[0].labels, ["meloetta"]);
    assert!(tracker.refresh(&issues[0]).await.is_err());
    let requests = requests.await.unwrap();
    assert!(requests[1].starts_with("GET /repos/test/repo/issues?page=2 "));
    assert!(requests[2].starts_with("GET /repos/test/repo/issues/2 "));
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
    assert!(tracker.candidates().await.is_err());
    assert_eq!(
        tracker.candidates().await.unwrap_err(),
        "GitHub rate limit still active"
    );
    assert_eq!(requests.await.unwrap().len(), 1);
}

#[tokio::test]
async fn incomplete_page_is_a_batch_error() {
    let (url, requests) = fixture(vec![
        response(
            "200 OK",
            "Link: </repos/test/repo/issues?page=2>; rel=\"next\"\r\n",
            &format!("[{ISSUE}]"),
        ),
        response("503 Service Unavailable", "", "{}"),
    ])
    .await;
    let tracker = GitHub::with_api(&url, "test/repo", "fixture-token".into()).unwrap();
    assert!(tracker.candidates().await.is_err());
    assert_eq!(requests.await.unwrap().len(), 2);
}
