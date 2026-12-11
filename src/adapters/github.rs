use crate::tracker::{Ticket, Tracker, normalized, parse_date};
use reqwest::{Client, Response, StatusCode, Url, header::HeaderMap};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{sync::Mutex, time::Instant};

pub mod publish;

fn http_client() -> Result<Client, String> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "cannot initialize GitHub HTTP client".into())
}

fn rate_limit_delay(headers: &HeaderMap, limited: bool, fallback: Duration) -> Option<Duration> {
    let number = |name| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
    };
    let retry_after = number("retry-after");
    let exhausted = number("x-ratelimit-remaining") == Some(0);
    if !limited && retry_after.is_none() && !exhausted {
        return None;
    }
    let reset_delay = if exhausted {
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        number("x-ratelimit-reset").map(|reset| reset.saturating_sub(epoch))
    } else {
        None
    };
    Some(
        retry_after
            .into_iter()
            .chain(reset_delay)
            .max()
            .map(Duration::from_secs)
            .unwrap_or(fallback)
            .max(Duration::from_secs(1)),
    )
}

pub struct GitHub {
    client: Client,
    issues: Url,
    token: String,
    next_request: Mutex<Option<Instant>>,
}

#[derive(Deserialize)]
struct Issue {
    id: u64,
    number: u64,
    title: String,
    state: String,
    body: Option<String>,
    html_url: Option<String>,
    labels: Vec<Label>,
    created_at: Option<String>,
    updated_at: Option<String>,
    #[serde(default)]
    pull_request: Option<Value>,
}

#[derive(Deserialize)]
struct Label {
    name: String,
}

impl GitHub {
    pub fn new(repository: &str, token: String) -> Result<Self, String> {
        Self::with_api("https://api.github.com/", repository, token)
    }

    pub fn with_api(api: &str, repository: &str, token: String) -> Result<Self, String> {
        let mut issues = Url::parse(api).map_err(|_| "invalid GitHub API URL")?;
        let (owner, name) = repository.split_once('/').ok_or("invalid repository")?;
        issues
            .path_segments_mut()
            .map_err(|_| "invalid GitHub API URL")?
            .pop_if_empty()
            .extend(["repos", owner, name, "issues"]);
        let client = http_client()?;
        Ok(Self {
            client,
            issues,
            token,
            next_request: Mutex::new(None),
        })
    }

    async fn get(&self, url: Url) -> Result<Response, String> {
        if url.origin() != self.issues.origin()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("GitHub pagination changed origin".into());
        }
        let mut limit = self.next_request.lock().await;
        if limit.is_some_and(|until| until > Instant::now()) {
            return Err("GitHub rate limit still active".into());
        }
        let response = self
            .client
            .get(url)
            .bearer_auth(&self.token)
            .header("User-Agent", "meloetta")
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|_| "GitHub request failed")?;
        let status = response.status();
        if let Some(delay) = rate_limit_delay(
            response.headers(),
            status == StatusCode::TOO_MANY_REQUESTS,
            Duration::from_secs(60),
        ) {
            *limit = Instant::now().checked_add(delay);
        }
        if !status.is_success() {
            return Err(format!("GitHub read failed with HTTP {status}"));
        }
        Ok(response)
    }

    fn normalize(issue: Issue) -> Result<Option<Ticket>, String> {
        if issue.pull_request.is_some() {
            return Ok(None);
        }
        let mut labels: Vec<_> = issue
            .labels
            .into_iter()
            .map(|label| normalized(&label.name))
            .filter(|label| !label.is_empty())
            .collect();
        labels.sort_unstable();
        labels.dedup();
        let valid_date = |raw: Option<String>| raw.filter(|value| parse_date(value).is_some());
        let ticket = Ticket {
            id: issue.id.to_string(),
            identifier: format!("GH-{}", issue.number),
            title: issue.title,
            description: issue.body,
            state: issue.state,
            url: issue.html_url,
            labels,
            dispatchable: true,
            created_at: valid_date(issue.created_at),
            updated_at: valid_date(issue.updated_at),
            native_ref: Some(json!({"number": issue.number})),
            ..Ticket::default()
        };
        if !ticket.valid() || issue.number == 0 || issue.id == 0 {
            return Err("GitHub returned an invalid ticket".into());
        }
        Ok(Some(ticket))
    }
}

impl Tracker for GitHub {
    fn can_refresh(&self, ticket: &Ticket) -> bool {
        publish::ticket_number(ticket).is_ok()
    }

    async fn issues_by_states(&self, states: &[String]) -> Result<Vec<Ticket>, String> {
        let state = match states {
            [] => return Ok(Vec::new()),
            [state] => state.as_str(),
            _ => "all",
        };
        let mut first = self.issues.clone();
        first
            .query_pairs_mut()
            .extend_pairs([("state", state), ("per_page", "100")]);
        let mut next = Some(first);
        let mut seen = HashSet::new();
        let mut result = Vec::new();
        while let Some(url) = next {
            if !seen.insert(url.clone()) {
                return Err("GitHub pagination loop".into());
            }
            let response = self.get(url.clone()).await?;
            next = next_link(&response, &url)?;
            let page: Vec<Issue> = response
                .json()
                .await
                .map_err(|_| "invalid GitHub issue page")?;
            for issue in page {
                if let Some(ticket) = Self::normalize(issue)?
                    && states.contains(&normalized(&ticket.state))
                {
                    result.push(ticket);
                }
            }
        }
        Ok(result)
    }

    async fn refresh(&self, ticket: &Ticket) -> Result<Option<Ticket>, String> {
        let number = ticket
            .native_ref
            .as_ref()
            .and_then(|value| value["number"].as_u64())
            .ok_or("GitHub ticket number missing")?;
        let mut url = self.issues.clone();
        url.path_segments_mut()
            .expect("HTTP base URL")
            .push(&number.to_string());
        let issue: Issue = self
            .get(url)
            .await?
            .json()
            .await
            .map_err(|_| "invalid GitHub issue")?;
        if issue.id.to_string() != ticket.id || issue.number != number {
            return Err("GitHub returned a different ticket".into());
        }
        Self::normalize(issue)
    }
}

fn next_link(response: &Response, base: &Url) -> Result<Option<Url>, String> {
    for value in response.headers().get_all("link") {
        let header = value
            .to_str()
            .map_err(|_| "invalid GitHub pagination header")?;
        for part in header.split(',') {
            if let Some((target, relation)) = part.trim().split_once('>') {
                if relation
                    .split(';')
                    .any(|attribute| attribute.trim() == "rel=\"next\"")
                {
                    let target = target.strip_prefix('<').ok_or("invalid GitHub next link")?;
                    return base
                        .join(target)
                        .map(Some)
                        .map_err(|_| "invalid GitHub next URL".into());
                }
            } else if part.contains("rel=\"next\"") {
                return Err("invalid GitHub next link".into());
            }
        }
    }
    Ok(None)
}
