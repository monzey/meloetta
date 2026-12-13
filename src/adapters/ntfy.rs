use crate::{
    agent::{SecretRedactor, sanitize_summary},
    orchestrator::{NotificationEvent, NotificationKind, Notifier},
    workflow::ResolvedNtfySettings,
};
use reqwest::{
    Client, Request, Url,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue},
};
use std::{future::Future, pin::Pin, time::Duration};

const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_CHARS: usize = 500;
const MAX_ERROR_CHARS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedNotification {
    pub title: String,
    pub click: Option<String>,
    pub body: String,
}

pub struct NtfyNotifier {
    client: Client,
    url: Url,
    token: Option<String>,
    events: Vec<NotificationKind>,
    timeout: Duration,
    secrets: SecretRedactor,
}

impl NtfyNotifier {
    pub fn new(settings: ResolvedNtfySettings) -> Result<Self, String> {
        let parsed = Url::parse(&settings.url)
            .map_err(|_| "notifications.ntfy.url must be a valid HTTP(S) topic URL".to_string())?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none_or(|host| host.is_empty())
            || parsed.path().trim_matches('/').is_empty()
        {
            return Err("notifications.ntfy.url must be a valid HTTP(S) topic URL".into());
        }
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(settings.timeout)
            .build()
            .map_err(|_| "cannot initialize ntfy HTTP client".to_string())?;

        let redactions = Self::secret_values(&settings);

        Ok(Self {
            client,
            url: parsed,
            token: settings.token,
            events: settings.events,
            timeout: settings.timeout,
            secrets: SecretRedactor::new(redactions),
        })
    }

    pub fn secret_values(settings: &ResolvedNtfySettings) -> Vec<String> {
        let mut redactions = vec![settings.url.clone()];
        if let Ok(parsed) = Url::parse(&settings.url) {
            redactions.push(parsed.as_str().to_owned());
            let mut without_query = parsed.clone();
            without_query.set_query(None);
            without_query.set_fragment(None);
            redactions.push(without_query.as_str().to_owned());
            if !parsed.username().is_empty() {
                redactions.push(parsed.username().to_owned());
            }
            if let Some(password) = parsed.password()
                && !password.is_empty()
            {
                redactions.push(password.to_owned());
            }
        }
        if let Some(token) = &settings.token {
            redactions.push(token.clone());
        }
        redactions
    }

    pub fn prepare(event: &NotificationEvent) -> PreparedNotification {
        let identifier = event
            .issue_identifier
            .as_deref()
            .and_then(|value| sanitize_summary(value, 64));

        let raw_title = match event.kind {
            NotificationKind::PrPublished => match &identifier {
                Some(id) => format!("{id} — PR publiée"),
                None => "Meloetta — PR publiée".into(),
            },
            NotificationKind::ReviewReady => match &identifier {
                Some(id) => format!("{id} — PR prête pour revue"),
                None => "Meloetta — PR prête pour revue".into(),
            },
            NotificationKind::CiFailed => match &identifier {
                Some(id) => format!("{id} — CI en échec"),
                None => "Meloetta — CI en échec".into(),
            },
            NotificationKind::AttemptFailed => match &identifier {
                Some(id) => format!("{id} — Échec définitif"),
                None => "Meloetta — Échec définitif".into(),
            },
            NotificationKind::QuotaWait => "Meloetta — Quotas épuisés".into(),
        };
        let title = sanitize_summary(&raw_title, MAX_TITLE_CHARS)
            .unwrap_or_else(|| "Meloetta — Notification".into());

        let click = match event.kind {
            NotificationKind::PrPublished | NotificationKind::ReviewReady => {
                event.pull_url.as_deref().or(event.issue_url.as_deref())
            }
            NotificationKind::CiFailed => event
                .run_url
                .as_deref()
                .or(event.pull_url.as_deref())
                .or(event.issue_url.as_deref()),
            NotificationKind::AttemptFailed => {
                event.issue_url.as_deref().or(event.pull_url.as_deref())
            }
            NotificationKind::QuotaWait => None,
        }
        .and_then(valid_click_url);

        let body = format_body(event);

        PreparedNotification { title, click, body }
    }

    pub fn build_request(&self, event: &NotificationEvent) -> Result<Request, String> {
        let prepared = Self::prepare(event);
        let title_header = HeaderValue::from_bytes(prepared.title.as_bytes())
            .map_err(|_| "invalid ntfy Title header".to_string())?;

        let mut builder = self
            .client
            .post(self.url.clone())
            .timeout(self.timeout)
            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
            .header("Title", title_header);

        if let Some(click) = &prepared.click {
            let click_header = HeaderValue::from_str(click)
                .map_err(|_| "invalid ntfy Click header".to_string())?;
            builder = builder.header("Click", click_header);
        }

        if let Some(token) = &self.token {
            let auth_header = HeaderValue::from_str(&format!("Bearer {token}"))
                .map_err(|_| "invalid ntfy Authorization header".to_string())?;
            builder = builder.header(AUTHORIZATION, auth_header);
        }

        builder
            .body(prepared.body)
            .build()
            .map_err(|error| self.format_reqwest_error(error))
    }

    pub fn sanitize_error(&self, raw: &str) -> String {
        let redacted = self.secrets.redact(raw);
        let without_urls = redact_http_urls(&redacted);
        sanitize_summary(&without_urls, MAX_ERROR_CHARS)
            .unwrap_or_else(|| "ntfy request failed".into())
    }

    fn format_reqwest_error(&self, error: reqwest::Error) -> String {
        if error.is_timeout() {
            return "ntfy request timed out".into();
        }
        let message = error.without_url().to_string();
        self.sanitize_error(&message)
    }

    pub fn classify_status(status: reqwest::StatusCode) -> Result<(), String> {
        if status.is_success() {
            Ok(())
        } else {
            Err(format!("ntfy HTTP status {}", status.as_u16()))
        }
    }
}

impl Notifier for NtfyNotifier {
    fn subscribes(&self, kind: NotificationKind) -> bool {
        self.events.contains(&kind)
    }

    fn timeout(&self) -> Duration {
        self.timeout
    }

    fn notify(
        &self,
        event: NotificationEvent,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
        Box::pin(async move {
            let request = self.build_request(&event)?;
            let response = self
                .client
                .execute(request)
                .await
                .map_err(|error| self.format_reqwest_error(error))?;
            Self::classify_status(response.status())
        })
    }
}

fn valid_click_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    Some(trimmed.to_owned())
}

fn short_commit(commit: Option<&str>) -> Option<String> {
    let trimmed = commit?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let short: String = trimmed
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(7)
        .collect();
    (!short.is_empty()).then_some(short)
}

fn format_body(event: &NotificationEvent) -> String {
    let mut lines = Vec::new();
    if event.kind == NotificationKind::QuotaWait {
        lines.push("Tous les agents configurés sont suspendus pour quota épuisé.".to_owned());
        if let Some(due_at) = event
            .due_at
            .as_deref()
            .and_then(|value| sanitize_summary(value, 64))
        {
            lines.push(format!("Prochaine échéance : {due_at}"));
        }
    } else {
        if let Some(title) = event
            .issue_title
            .as_deref()
            .and_then(|value| sanitize_summary(value, 240))
        {
            lines.push(title);
        }
        let sha = short_commit(event.commit.as_deref());
        match event.kind {
            NotificationKind::PrPublished => {
                if let Some(sha) = sha {
                    lines.push(format!("Commit : {sha}"));
                } else {
                    lines.push("PR publiée.".to_owned());
                }
            }
            NotificationKind::ReviewReady => {
                if let Some(sha) = sha {
                    lines.push(format!("Commit : {sha} — CI validée, prête pour revue"));
                } else {
                    lines.push("CI validée, prête pour revue.".to_owned());
                }
            }
            NotificationKind::CiFailed => {
                if let Some(sha) = sha {
                    lines.push(format!("Commit : {sha} — CI en échec"));
                } else {
                    lines.push("CI en échec.".to_owned());
                }
            }
            NotificationKind::AttemptFailed => {
                if let Some(reason) = event
                    .reason
                    .as_deref()
                    .and_then(|value| sanitize_summary(value, 160))
                {
                    lines.push(format!("Motif : {reason}"));
                } else {
                    lines.push("Échec définitif.".to_owned());
                }
            }
            NotificationKind::QuotaWait => unreachable!(),
        }
    }
    let joined = lines.join("\n");
    if joined.chars().count() <= MAX_BODY_CHARS {
        joined
    } else {
        let prefix: String = joined.chars().take(MAX_BODY_CHARS - 1).collect();
        format!("{}…", prefix.trim_end())
    }
}

fn redact_http_urls(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = find_http_scheme(rest) {
        output.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let end = after
            .find(|ch: char| ch.is_whitespace() || matches!(ch, ')' | '(' | '"' | '\'' | '>' | ']'))
            .unwrap_or(after.len());
        output.push_str("[REDACTED]");
        rest = &after[end..];
    }
    output.push_str(rest);
    output
}

fn find_http_scheme(text: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    let http = lower.find("http://");
    let https = lower.find("https://");
    match (http, https) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) | (None, Some(a)) => Some(a),
        (None, None) => None,
    }
}
