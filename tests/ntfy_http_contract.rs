use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use meloetta::{
    adapters::ntfy::NtfyNotifier,
    orchestrator::{NotificationEvent, NotificationKind, Notifier},
    tracker::Ticket,
    workflow::ResolvedNtfySettings,
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::net::TcpListener;

#[derive(Clone, Default)]
struct CapturedRequest {
    title: Option<String>,
    click: Option<String>,
    authorization: Option<String>,
    body: String,
}

#[derive(Clone)]
struct ServerState {
    captured: Arc<Mutex<Vec<CapturedRequest>>>,
    status: StatusCode,
    delay: Duration,
}

async fn handle_post(
    State(state): State<ServerState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, &'static str) {
    if !state.delay.is_zero() {
        tokio::time::sleep(state.delay).await;
    }
    let header_utf8 = |name: &str| {
        headers
            .get(name)
            .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
    };
    state.captured.lock().unwrap().push(CapturedRequest {
        title: header_utf8("title"),
        click: header_utf8("click"),
        authorization: header_utf8("authorization"),
        body: String::from_utf8_lossy(&body).into_owned(),
    });
    (state.status, "secret-topic-echo-must-not-leak")
}

async fn spawn_ntfy_server(
    path: &str,
    status: StatusCode,
    delay: Duration,
) -> (
    String,
    Arc<Mutex<Vec<CapturedRequest>>>,
    tokio::task::JoinHandle<()>,
) {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let state = ServerState {
        captured: captured.clone(),
        status,
        delay,
    };
    let app = Router::new()
        .route(path, post(handle_post))
        .with_state(state);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}{path}"), captured, handle)
}

fn sample_event(kind: NotificationKind) -> NotificationEvent {
    let ticket = Ticket {
        id: "issue-50".into(),
        identifier: "GH-50".into(),
        title: "Notifications ntfy".into(),
        url: Some("https://github.com/monzey/meloetta/issues/50".into()),
        ..Ticket::default()
    };
    let mut event = NotificationEvent::for_ticket(kind, &ticket);
    event.pull_url = Some("https://github.com/monzey/meloetta/pull/150".into());
    event.commit = Some("deadbeef12345678".into());
    event
}

#[tokio::test]
async fn ntfy_delivers_headers_bearer_auth_and_body_over_http() {
    let (url, captured, server) =
        spawn_ntfy_server("/meloetta-live-topic", StatusCode::OK, Duration::ZERO).await;

    let authed = NtfyNotifier::new(ResolvedNtfySettings {
        url: url.clone(),
        token: Some("tk_live_secret_99".into()),
        events: vec![NotificationKind::PrPublished, NotificationKind::ReviewReady],
        timeout: Duration::from_secs(5),
    })
    .unwrap();
    authed
        .notify(sample_event(NotificationKind::PrPublished))
        .await
        .unwrap();

    let unauthed = NtfyNotifier::new(ResolvedNtfySettings {
        url,
        token: None,
        events: vec![NotificationKind::ReviewReady],
        timeout: Duration::from_secs(5),
    })
    .unwrap();
    unauthed
        .notify(sample_event(NotificationKind::ReviewReady))
        .await
        .unwrap();

    let requests = captured.lock().unwrap().clone();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].title.as_deref(), Some("GH-50 — PR publiée"));
    assert_eq!(
        requests[0].click.as_deref(),
        Some("https://github.com/monzey/meloetta/pull/150")
    );
    assert_eq!(
        requests[0].authorization.as_deref(),
        Some("Bearer tk_live_secret_99")
    );
    assert!(requests[0].body.contains("Notifications ntfy"));
    assert!(requests[0].body.contains("deadbee"));

    assert_eq!(
        requests[1].title.as_deref(),
        Some("GH-50 — PR prête pour revue")
    );
    assert_eq!(
        requests[1].click.as_deref(),
        Some("https://github.com/monzey/meloetta/pull/150")
    );
    assert!(requests[1].authorization.is_none());
    assert!(requests[1].body.contains("deadbee"));

    server.abort();
}

#[tokio::test]
async fn ntfy_http_status_timeout_and_connection_errors_redact_topic_url_and_token() {
    // 1. HTTP 500 does not leak topic URL, response body or token
    let (err_url, _captured, err_server) = spawn_ntfy_server(
        "/secret-topic-status-500",
        StatusCode::INTERNAL_SERVER_ERROR,
        Duration::ZERO,
    )
    .await;
    let notifier = NtfyNotifier::new(ResolvedNtfySettings {
        url: err_url.clone(),
        token: Some("tk_secret_500".into()),
        events: vec![NotificationKind::PrPublished],
        timeout: Duration::from_secs(5),
    })
    .unwrap();
    let error = notifier
        .notify(sample_event(NotificationKind::PrPublished))
        .await
        .unwrap_err();
    assert_eq!(error, "ntfy HTTP status 500");
    assert!(!error.contains("secret-topic-status-500"));
    assert!(!error.contains("tk_secret_500"));
    assert!(!error.contains("secret-topic-echo"));
    err_server.abort();

    // 2. Timeout produces a clean redacted timeout error
    let (slow_url, _captured, slow_server) = spawn_ntfy_server(
        "/secret-topic-timeout",
        StatusCode::OK,
        Duration::from_secs(5),
    )
    .await;
    let slow_notifier = NtfyNotifier::new(ResolvedNtfySettings {
        url: slow_url.clone(),
        token: Some("tk_secret_timeout".into()),
        events: vec![NotificationKind::PrPublished],
        timeout: Duration::from_millis(150),
    })
    .unwrap();
    let error = slow_notifier
        .notify(sample_event(NotificationKind::PrPublished))
        .await
        .unwrap_err();
    assert_eq!(error, "ntfy request timed out");
    assert!(!error.contains("secret-topic-timeout"));
    assert!(!error.contains("tk_secret_timeout"));
    slow_server.abort();

    // 3. Real reqwest connection error (which internally embeds the full URL) is redacted
    let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_addr = closed_listener.local_addr().unwrap();
    drop(closed_listener);
    let unreachable_url = format!("http://{closed_addr}/ultra-secret-topic-path");
    let unreachable = NtfyNotifier::new(ResolvedNtfySettings {
        url: unreachable_url.clone(),
        token: Some("tk_secret_connect".into()),
        events: vec![NotificationKind::PrPublished],
        timeout: Duration::from_secs(2),
    })
    .unwrap();
    let error = unreachable
        .notify(sample_event(NotificationKind::PrPublished))
        .await
        .unwrap_err();
    assert!(!error.is_empty());
    assert!(!error.contains("ultra-secret-topic-path"), "{error}");
    assert!(!error.contains(&unreachable_url), "{error}");
    assert!(!error.contains("tk_secret_connect"), "{error}");
}
