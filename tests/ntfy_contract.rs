use meloetta::{
    adapters::ntfy::NtfyNotifier,
    orchestrator::{NotificationEvent, NotificationKind, Notifier},
    tracker::Ticket,
    workflow::ResolvedNtfySettings,
};
use reqwest::{Method, StatusCode};
use std::time::Duration;

fn sample_ticket() -> Ticket {
    Ticket {
        id: "issue-46".into(),
        identifier: "GH-46".into(),
        title: "Corriger la synchronisation GitHub".into(),
        url: Some("https://github.com/monzey/meloetta/issues/46".into()),
        ..Ticket::default()
    }
}

fn notifier(token: Option<&str>, events: Vec<NotificationKind>) -> NtfyNotifier {
    NtfyNotifier::new(ResolvedNtfySettings {
        url: "https://ntfy.example/meloetta-secret-topic-9876".into(),
        token: token.map(str::to_owned),
        events,
        timeout: Duration::from_secs(10),
    })
    .unwrap()
}

#[test]
fn ntfy_request_sets_title_click_body_and_optional_bearer_auth_for_all_events() {
    let ticket = sample_ticket();
    let authed = notifier(
        Some("tk_super_secret_ntfy_token"),
        vec![
            NotificationKind::PrPublished,
            NotificationKind::ReviewReady,
            NotificationKind::CiFailed,
            NotificationKind::AttemptFailed,
            NotificationKind::QuotaWait,
        ],
    );
    let unauthed = notifier(None, vec![NotificationKind::PrPublished]);

    // 1. pr_published
    let mut published = NotificationEvent::for_ticket(NotificationKind::PrPublished, &ticket);
    published.pull_url = Some("https://github.com/monzey/meloetta/pull/99".into());
    published.commit = Some("abcdef1234567890".into());

    let req = authed.build_request(&published).unwrap();
    assert_eq!(req.method(), Method::POST);
    assert_eq!(
        req.url().as_str(),
        "https://ntfy.example/meloetta-secret-topic-9876"
    );
    assert_eq!(
        req.headers().get("Title").unwrap().as_bytes(),
        "GH-46 — PR publiée".as_bytes()
    );
    assert_eq!(
        req.headers().get("Click").unwrap().to_str().unwrap(),
        "https://github.com/monzey/meloetta/pull/99"
    );
    assert_eq!(
        req.headers()
            .get("Authorization")
            .unwrap()
            .to_str()
            .unwrap(),
        "Bearer tk_super_secret_ntfy_token"
    );
    let body = std::str::from_utf8(req.body().unwrap().as_bytes().unwrap()).unwrap();
    assert!(
        body.contains("Corriger la synchronisation GitHub"),
        "{body}"
    );
    assert!(body.contains("abcdef1"), "{body}");
    assert!(!body.contains("tk_super_secret_ntfy_token"), "{body}");

    let unauthed_req = unauthed.build_request(&published).unwrap();
    assert!(unauthed_req.headers().get("Authorization").is_none());

    // 2. review_ready
    let mut ready = NotificationEvent::for_ticket(NotificationKind::ReviewReady, &ticket);
    ready.pull_url = Some("https://github.com/monzey/meloetta/pull/99".into());
    ready.commit = Some("abcdef1234567890".into());
    let req = authed.build_request(&ready).unwrap();
    assert_eq!(
        req.headers().get("Title").unwrap().as_bytes(),
        "GH-46 — PR prête pour revue".as_bytes()
    );
    assert_eq!(
        req.headers().get("Click").unwrap().to_str().unwrap(),
        "https://github.com/monzey/meloetta/pull/99"
    );
    let body = std::str::from_utf8(req.body().unwrap().as_bytes().unwrap()).unwrap();
    assert!(body.contains("abcdef1"), "{body}");

    // 3. ci_failed (Click prefers run_url, falls back to pull_url)
    let mut ci_failed = NotificationEvent::for_ticket(NotificationKind::CiFailed, &ticket);
    ci_failed.pull_url = Some("https://github.com/monzey/meloetta/pull/99".into());
    ci_failed.run_url = Some("https://github.com/monzey/meloetta/actions/runs/555".into());
    ci_failed.commit = Some("1234567890abcdef".into());
    let req = authed.build_request(&ci_failed).unwrap();
    assert_eq!(
        req.headers().get("Title").unwrap().as_bytes(),
        "GH-46 — CI en échec".as_bytes()
    );
    assert_eq!(
        req.headers().get("Click").unwrap().to_str().unwrap(),
        "https://github.com/monzey/meloetta/actions/runs/555"
    );
    ci_failed.run_url = None;
    let req_fallback = authed.build_request(&ci_failed).unwrap();
    assert_eq!(
        req_fallback
            .headers()
            .get("Click")
            .unwrap()
            .to_str()
            .unwrap(),
        "https://github.com/monzey/meloetta/pull/99"
    );

    // 4. attempt_failed (Click prefers issue_url, falls back to pull_url)
    let mut failed = NotificationEvent::for_ticket(NotificationKind::AttemptFailed, &ticket);
    failed.reason = Some("max_failures_reached".into());
    failed.pull_url = Some("https://github.com/monzey/meloetta/pull/99".into());
    let req = authed.build_request(&failed).unwrap();
    assert_eq!(
        req.headers().get("Title").unwrap().as_bytes(),
        "GH-46 — Échec définitif".as_bytes()
    );
    assert_eq!(
        req.headers().get("Click").unwrap().to_str().unwrap(),
        "https://github.com/monzey/meloetta/issues/46"
    );
    let body = std::str::from_utf8(req.body().unwrap().as_bytes().unwrap()).unwrap();
    assert!(body.contains("max_failures_reached"), "{body}");

    failed.issue_url = None;
    let req_fallback = authed.build_request(&failed).unwrap();
    assert_eq!(
        req_fallback
            .headers()
            .get("Click")
            .unwrap()
            .to_str()
            .unwrap(),
        "https://github.com/monzey/meloetta/pull/99"
    );

    // 5. quota_wait (no Click header, includes due_at)
    let quota = NotificationEvent::quota_wait("2026-12-13T16:00:00Z".into());
    let req = authed.build_request(&quota).unwrap();
    assert_eq!(
        req.headers().get("Title").unwrap().as_bytes(),
        "Meloetta — Quotas épuisés".as_bytes()
    );
    assert!(req.headers().get("Click").is_none());
    let body = std::str::from_utf8(req.body().unwrap().as_bytes().unwrap()).unwrap();
    assert!(body.contains("2026-12-13T16:00:00Z"), "{body}");
}

#[test]
fn ntfy_body_sanitizes_control_chars_and_secrets_in_ticket_title() {
    let mut ticket = sample_ticket();
    ticket.title = "Fix\r\nMELOETTA_TOKEN=ghp_1234567890abcdef Bearer secret_jwt".into();
    let mut event = NotificationEvent::for_ticket(NotificationKind::PrPublished, &ticket);
    event.pull_url = Some("https://github.com/monzey/meloetta/pull/99".into());
    event.commit = Some("abcdef1234567890".into());

    let prepared = NtfyNotifier::prepare(&event);
    assert!(!prepared.body.contains("ghp_1234567890abcdef"));
    assert!(!prepared.body.contains("secret_jwt"));
    assert!(prepared.body.contains("[REDACTED]"));
}

#[test]
fn ntfy_subscribes_only_to_configured_events() {
    let default_notifier = notifier(
        None,
        vec![NotificationKind::PrPublished, NotificationKind::ReviewReady],
    );
    assert!(default_notifier.subscribes(NotificationKind::PrPublished));
    assert!(default_notifier.subscribes(NotificationKind::ReviewReady));
    assert!(!default_notifier.subscribes(NotificationKind::CiFailed));
    assert!(!default_notifier.subscribes(NotificationKind::AttemptFailed));
    assert!(!default_notifier.subscribes(NotificationKind::QuotaWait));
}

#[test]
fn ntfy_diagnostics_redact_token_embedded_credentials_and_full_topic_url() {
    let settings = ResolvedNtfySettings {
        url: "https://alice:topsecretpw@ntfy.example/meloetta-private-topic?priority=high".into(),
        token: Some("tk_ntfy_secret_42".into()),
        events: vec![NotificationKind::PrPublished],
        timeout: Duration::from_secs(5),
    };
    let secret_values = NtfyNotifier::secret_values(&settings);
    assert!(secret_values.iter().any(|value| value == "alice"));
    assert!(secret_values.iter().any(|value| value == "topsecretpw"));
    assert!(
        secret_values
            .iter()
            .any(|value| value == "tk_ntfy_secret_42")
    );
    assert!(
        secret_values
            .iter()
            .any(|value| value == "https://alice:topsecretpw@ntfy.example/meloetta-private-topic")
    );
    let notifier = NtfyNotifier::new(settings).unwrap();

    let raw_reqwest_like = "error sending request for url (https://alice:topsecretpw@ntfy.example/meloetta-private-topic?priority=high): tcp connect failed with Authorization: Bearer tk_ntfy_secret_42 and mirror https://ntfy.example/meloetta-private-topic";
    let sanitized = notifier.sanitize_error(raw_reqwest_like);
    assert!(!sanitized.contains("meloetta-private-topic"), "{sanitized}");
    assert!(!sanitized.contains("ntfy.example"), "{sanitized}");
    assert!(!sanitized.contains("topsecretpw"), "{sanitized}");
    assert!(!sanitized.contains("alice"), "{sanitized}");
    assert!(!sanitized.contains("tk_ntfy_secret_42"), "{sanitized}");
    assert!(sanitized.contains("[REDACTED]"), "{sanitized}");

    assert!(NtfyNotifier::classify_status(StatusCode::OK).is_ok());
    assert!(NtfyNotifier::classify_status(StatusCode::NO_CONTENT).is_ok());
    assert_eq!(
        NtfyNotifier::classify_status(StatusCode::UNAUTHORIZED).unwrap_err(),
        "ntfy HTTP status 401"
    );
    assert_eq!(
        NtfyNotifier::classify_status(StatusCode::INTERNAL_SERVER_ERROR).unwrap_err(),
        "ntfy HTTP status 500"
    );
}
