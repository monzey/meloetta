use crate::tracker::{Attachment, Blocker, Routing, Ticket, Tracker, normalized, parse_date};
use reqwest::{Client, Response, StatusCode, Url, header::HeaderMap};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{sync::Mutex, time::Instant};

pub(crate) mod attachments;
pub mod project;
pub mod publish;

pub(crate) fn http_client() -> Result<Client, String> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "cannot initialize GitHub HTTP client".into())
}

pub(crate) fn rate_limit_delay(
    headers: &HeaderMap,
    limited: bool,
    fallback: Duration,
) -> Option<Duration> {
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
    assignee: Option<String>,
    client: Client,
    issues: Url,
    repository: String,
    token: String,
    next_request: Mutex<Option<Instant>>,
}

#[derive(Deserialize)]
struct Issue {
    #[serde(default)]
    assignees: Value,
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

#[derive(Deserialize)]
struct Dependency {
    id: u64,
    number: u64,
    state: String,
    repository_url: Option<String>,
}

impl Dependency {
    fn normalize(self, repository: &str) -> Result<Blocker, String> {
        if self.id == 0 || self.number == 0 || self.state.trim().is_empty() {
            return Err("GitHub returned an invalid dependency".into());
        }
        let mut identifier = format!("GH-{}", self.number);
        if let Some(repository_url) = self.repository_url {
            let url = Url::parse(&repository_url)
                .map_err(|_| "GitHub returned an invalid dependency repository")?;
            let mut segments = url.path().trim_end_matches('/').rsplit('/');
            let (Some(name), Some(owner), Some("repos")) =
                (segments.next(), segments.next(), segments.next())
            else {
                return Err("GitHub returned an invalid dependency repository".into());
            };
            if owner.is_empty() || name.is_empty() {
                return Err("GitHub returned an invalid dependency repository".into());
            }
            let scope = format!("{owner}/{name}");
            if !scope.eq_ignore_ascii_case(repository) {
                identifier = format!("{scope}#{}", self.number);
            }
        }
        Ok(Blocker {
            id: Some(self.id.to_string()),
            identifier: Some(identifier),
            state: Some(self.state),
        })
    }
}

fn matches_assignee(filter: Option<&str>, users: &Value) -> bool {
    filter.is_none_or(|login| {
        users.as_array().is_some_and(|users| {
            users
                .iter()
                .filter_map(|user| user["login"].as_str())
                .any(|candidate| candidate.eq_ignore_ascii_case(login))
        })
    })
}

impl GitHub {
    pub fn with_assignee(mut self, assignee: Option<String>) -> Self {
        self.assignee = assignee;
        self
    }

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
            repository: repository.into(),
            token,
            assignee: None,
            next_request: Mutex::new(None),
        })
    }

    async fn get(&self, url: Url, allow_unsupported: bool) -> Result<Response, String> {
        self.get_accept(url, allow_unsupported, "application/vnd.github+json")
            .await
    }

    async fn get_accept(
        &self,
        url: Url,
        allow_unsupported: bool,
        accept: &str,
    ) -> Result<Response, String> {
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
            .header("Accept", accept)
            .send()
            .await
            .map_err(|_| "GitHub request failed")?;
        let status = response.status();
        let delay = rate_limit_delay(
            response.headers(),
            status == StatusCode::TOO_MANY_REQUESTS,
            Duration::from_secs(60),
        );
        if let Some(delay) = delay {
            *limit = Instant::now().checked_add(delay);
        }
        if status.is_success()
            || (allow_unsupported && status == StatusCode::NOT_IMPLEMENTED && delay.is_none())
        {
            return Ok(response);
        }
        Err(format!("GitHub read failed with HTTP {status}"))
    }

    pub(crate) async fn attachment_comment_sources(
        &self,
        number: u64,
        mut references: usize,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Vec<attachments::Source> {
        let mut url = self.issue_url(number);
        url.path_segments_mut()
            .expect("HTTP base URL")
            .push("comments");
        url.query_pairs_mut().append_pair("per_page", "100");
        let mut next = Some(url);
        let mut seen = HashSet::new();
        let mut sources = Vec::new();
        let mut pages = 0usize;
        while let Some(url) = next {
            if cancelled() || !attachments::should_fetch_comment_page(pages, references) {
                break;
            }
            if !seen.insert(url.clone()) {
                tracing::warn!(event = "attachment_unavailable", reason = "request_failed");
                break;
            }
            let response = match self
                .get_accept(url.clone(), false, "application/vnd.github.html+json")
                .await
            {
                Ok(response) => response,
                Err(error) => {
                    tracing::warn!(
                        event = "attachment_unavailable",
                        reason = "request_failed",
                        error = %error
                    );
                    break;
                }
            };
            pages += 1;
            let followed = match next_link(&response, &url) {
                Ok(followed) => followed,
                Err(error) => {
                    tracing::warn!(
                        event = "attachment_unavailable",
                        reason = "request_failed",
                        error = %error
                    );
                    break;
                }
            };
            let page: Vec<Value> = match response.json().await {
                Ok(page) => page,
                Err(error) => {
                    tracing::warn!(
                        event = "attachment_unavailable",
                        reason = "request_failed",
                        error = %error
                    );
                    break;
                }
            };
            let count = page.len();
            for source in attachments::sources_from_comments(&page) {
                if references >= attachments::MAX_REPORTED {
                    break;
                }
                references += attachments::reference_count(&source.body, &self.repository);
                sources.push(source);
            }
            next = if count < 100 { None } else { followed };
            if pages >= attachments::MAX_COMMENT_PAGES && next.is_some() {
                tracing::warn!(event = "attachment_unavailable", reason = "limit");
            }
        }
        sources
    }

    fn issue_url(&self, number: u64) -> Url {
        let mut url = self.issues.clone();
        url.path_segments_mut()
            .expect("HTTP base URL")
            .push(&number.to_string());
        url
    }

    async fn read_issue(&self, number: u64) -> Result<Issue, String> {
        let issue: Issue = self
            .get(self.issue_url(number), false)
            .await?
            .json()
            .await
            .map_err(|_| "invalid GitHub issue")?;
        if issue.number != number {
            return Err("GitHub returned a different ticket".into());
        }
        Ok(issue)
    }

    pub(crate) async fn blocked_by(&self, number: u64) -> Result<Vec<Blocker>, String> {
        let mut first = self.issue_url(number);
        first
            .path_segments_mut()
            .expect("HTTP base URL")
            .extend(["dependencies", "blocked_by"]);
        first.query_pairs_mut().append_pair("per_page", "100");
        let mut next = Some(first);
        let mut seen = HashSet::new();
        let mut blockers = Vec::new();
        while let Some(url) = next {
            if !seen.insert(url.clone()) {
                return Err("GitHub pagination loop".into());
            }
            // Only a 501 on the first page explicitly signals an unsupported endpoint.
            let response = self.get(url.clone(), seen.len() == 1).await?;
            if response.status() == StatusCode::NOT_IMPLEMENTED {
                return Ok(Vec::new());
            }
            next = next_link(&response, &url)?;
            let page: Vec<Dependency> = response
                .json()
                .await
                .map_err(|_| "invalid GitHub dependency page")?;
            for dependency in page {
                blockers.push(dependency.normalize(&self.repository)?);
            }
        }
        Ok(blockers)
    }

    async fn enrich(
        &self,
        mut ticket: Ticket,
        number: u64,
        routing: Routing<'_>,
    ) -> Result<Ticket, String> {
        if ticket.dispatchable && routing.matches(&ticket) {
            ticket.blocked_by = self
                .blocked_by(number)
                .await
                .map_err(|reason| format!("{} dependencies: {reason}", ticket.identifier))?;
            ticket.dispatchable = ticket.blocked_by.iter().all(|blocker| {
                blocker
                    .state
                    .as_deref()
                    .is_some_and(|state| routing.terminal(state))
            });
        }
        Ok(ticket)
    }

    fn normalize(&self, issue: Issue) -> Result<Option<Ticket>, String> {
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
            dispatchable: matches_assignee(self.assignee.as_deref(), &issue.assignees),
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

    async fn issue_by_identifier(
        &self,
        identifier: &str,
        routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        let number = identifier
            .strip_prefix("GH-")
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|number| *number > 0 && identifier == format!("GH-{number}"))
            .ok_or("invalid GitHub ticket identifier")?;
        let Some(ticket) = self.normalize(self.read_issue(number).await?)? else {
            return Ok(None);
        };
        self.enrich(ticket, number, routing).await.map(Some)
    }

    async fn issues_by_states(
        &self,
        states: &[String],
        routing: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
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
            let response = self.get(url.clone(), false).await?;
            next = next_link(&response, &url)?;
            let page: Vec<Issue> = response
                .json()
                .await
                .map_err(|_| "invalid GitHub issue page")?;
            for issue in page {
                let number = issue.number;
                if let Some(ticket) = self.normalize(issue)?
                    && states.contains(&normalized(&ticket.state))
                {
                    result.push(self.enrich(ticket, number, routing).await?);
                }
            }
        }
        Ok(result)
    }

    async fn refresh(
        &self,
        ticket: &Ticket,
        routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        let number = ticket
            .native_ref
            .as_ref()
            .and_then(|value| value["number"].as_u64())
            .ok_or("GitHub ticket number missing")?;
        let issue = self.read_issue(number).await?;
        if issue.id.to_string() != ticket.id {
            return Err("GitHub returned a different ticket".into());
        }
        let Some(current) = self.normalize(issue)? else {
            return Ok(None);
        };
        self.enrich(current, number, routing).await.map(Some)
    }

    async fn materialize_attachments(
        &self,
        ticket: &Ticket,
        workspace: &Path,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Vec<Attachment> {
        let Some(number) = ticket
            .native_ref
            .as_ref()
            .and_then(|value| value["number"].as_u64())
            .filter(|number| *number > 0)
        else {
            return Vec::new();
        };
        let (owner, name) = self
            .repository
            .split_once('/')
            .unwrap_or((self.repository.as_str(), ""));
        let plan = if owner.is_empty() || name.is_empty() {
            attachments::HtmlPlan::None
        } else {
            attachments::HtmlPlan::Rest(self.issue_url(number))
        };
        let body = ticket.description.clone().unwrap_or_default();
        let references = attachments::reference_count(&body, &self.repository);
        let mut sources = vec![attachments::Source { body, html: None }];
        if attachments::should_fetch_comment_page(0, references) && !cancelled() {
            sources.extend(
                self.attachment_comment_sources(number, references, cancelled)
                    .await,
            );
        }
        attachments::materialize_issue(
            &sources,
            &self.repository,
            workspace,
            &self.client,
            &self.token,
            &plan,
            cancelled,
        )
        .await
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
