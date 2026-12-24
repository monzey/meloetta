use super::{http_client, rate_limit_delay};
use crate::{
    agent::MergeConflict,
    tracker::Ticket,
    workflow::{GitHubBlockedSettings, GitHubReviewSettings, repository_parts},
    workspace::{WORKSPACE_BASE_REF, WorkspaceBaseSync},
};
use reqwest::{Client, Method, RequestBuilder, StatusCode, Url, header::HeaderMap};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, pin::Pin, process::Stdio, sync::Arc, time::Duration};
use tokio::{
    process::Command,
    sync::Mutex,
    time::{Instant, timeout},
};

pub const TOKEN_ENV: &str = "MELOETTA_GITHUB_PUBLISH_TOKEN";
pub const HEAD_TOKEN_ENV: &str = "MELOETTA_GITHUB_HEAD_TOKEN";
pub const TOOL_NAME: &str = "github_publish";
pub use review::{FEEDBACK_TOOL, HANDOFF_TOOL};
const BRANCH_NAMESPACE: &str = "meloetta";
const MAX_TEXT: usize = 4000;
const MAX_BODY: usize = 8000;
const MAX_TITLE: usize = 200;
const REVIEW_START: &str = "<!-- meloetta:review -->";
const REVIEW_END: &str = "<!-- /meloetta:review -->";
const GIT_CREDENTIAL_ENV: &str = "MELOETTA_GIT_PUSH_CREDENTIAL";
const GIT_CREDENTIAL_HELPER: &str = "credential.helper=!f() { if [ \"$1\" = get ]; then printf 'username=x-access-token\\npassword=%s\\n' \"$MELOETTA_GIT_PUSH_CREDENTIAL\"; fi; }; f";
const FORK_CI_LIMIT: &str = "A fork pull request may be waiting for a maintainer to approve Actions, or Actions may be disabled on the fork. Upstream secrets are not available to that workflow. Meloetta does not widen permissions or switch the workflow to pull_request_target.";

mod binding;
mod blocked;
mod review;
mod session;
pub(crate) mod source;
pub(crate) use session::PublicationSession;

#[derive(Clone)]
pub struct Publisher {
    policy: Option<crate::workflow::BranchPolicy>,
    registry: Option<std::path::PathBuf>,
    binding: Option<binding::Binding>,
    source: Option<String>,
    repository: String,
    tracker_repository: String,
    branch_prefix: String,
    base: String,
    api_repo: Url,
    api_tracker: Url,
    remote: String,
    token: Arc<str>,
    tracker_token: String,
    additional_log_secrets: Vec<String>,
    api: Arc<dyn Api>,
    review: Option<GitHubReviewSettings>,
    blocked: Option<GitHubBlockedSettings>,
    project_active_states: Vec<String>,
    project_terminal_states: Vec<String>,
    fork: Option<HeadRepository>,
}

#[derive(Clone)]
struct HeadRepository {
    repository: String,
    api_repo: Url,
    remote: String,
    token: Arc<str>,
    api: Arc<dyn Api>,
}

pub(super) struct ProjectItemStatus {
    pub(super) project_id: String,
    pub(super) item_id: String,
    pub(super) field_id: String,
    pub(super) current_status: Option<String>,
    pub(super) options: Vec<(String, String)>,
}

type ApiResult<'a> = Pin<Box<dyn Future<Output = Result<Value, String>> + Send + 'a>>;
type LogResult<'a> = Pin<Box<dyn Future<Output = Option<Vec<u8>>> + Send + 'a>>;

trait Api: Send + Sync {
    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_>;
    fn job_log(&self, url: Url) -> LogResult<'_>;
}

struct GitHubHttp {
    client: Client,
    token: Arc<str>,
    limit: Mutex<PublicationRateLimit>,
}

impl GitHubHttp {
    fn authenticated(&self, method: Method, url: Url) -> RequestBuilder {
        self.client
            .request(method, url)
            .bearer_auth(&*self.token)
            .header("User-Agent", "meloetta")
            .header("Accept", "application/vnd.github+json")
    }
}

#[derive(Default)]
struct PublicationRateLimit {
    until: Option<Instant>,
    consecutive: u32,
}

impl PublicationRateLimit {
    fn observe(&mut self, status: StatusCode, headers: &HeaderMap, body: Option<&Value>) {
        let secondary = matches!(status, StatusCode::FORBIDDEN | StatusCode::OK)
            && body
                .and_then(|body| {
                    body["message"]
                        .as_str()
                        .or_else(|| body.pointer("/errors/0/message").and_then(Value::as_str))
                })
                .is_some_and(|message| {
                    let message = message.to_ascii_lowercase();
                    message.contains("secondary rate limit") || message.contains("abuse detection")
                });
        let fallback = Duration::from_secs(60 * (1 << self.consecutive.min(4)));
        if let Some(delay) = rate_limit_delay(
            headers,
            status == StatusCode::TOO_MANY_REQUESTS || secondary,
            fallback,
        ) {
            let now = Instant::now();
            self.until = Some(now.checked_add(delay).unwrap_or(now + fallback));
            self.consecutive = self.consecutive.saturating_add(1);
        } else if status.is_success() {
            *self = Self::default();
        }
    }
}

impl Api for GitHubHttp {
    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_> {
        Box::pin(async move {
            let mut limit = self.limit.lock().await;
            if limit.until.is_some_and(|until| until > Instant::now()) {
                return Err("GitHub rate limit still active".into());
            }
            let mut request = self.authenticated(method, url);
            if let Some(payload) = payload {
                request = request.json(&payload);
            }
            let response = request.send().await.map_err(|_| "GitHub request failed")?;
            let status = response.status();
            let headers = response.headers().clone();
            let body = response.json().await;
            limit.observe(status, &headers, body.as_ref().ok());
            if !status.is_success() {
                return Err(format!("GitHub returned HTTP {}", status.as_u16()));
            }
            body.map_err(|_| "invalid GitHub response".into())
        })
    }

    fn job_log(&self, url: Url) -> LogResult<'_> {
        Box::pin(self.download_job_log(url))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication<'a> {
    source: Option<&'a str>,
    target: Option<&'a str>,
    pull_number: Option<u64>,
    commit: &'a str,
    #[serde(borrow, default, deserialize_with = "present_text")]
    title: Option<&'a str>,
    #[serde(borrow, default, deserialize_with = "present_text")]
    body: Option<&'a str>,
    #[serde(borrow, default, deserialize_with = "present_text")]
    summary: Option<&'a str>,
    #[serde(borrow, default, deserialize_with = "present_text")]
    checks: Option<&'a str>,
    #[serde(default)]
    draft: bool,
}

fn present_text<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<&'de str>, D::Error> {
    <&str>::deserialize(deserializer).map(Some)
}

impl Publication<'_> {
    fn editorial_body(&self) -> Result<String, String> {
        match (self.body, self.summary, self.checks) {
            (Some(body), None, None) => editorial_text("body", body, MAX_BODY),
            (None, Some(summary), Some(checks)) => Ok(format!(
                "## Résumé\n\n{}\n\n## Vérifications\n\n{}",
                editorial_text("summary", summary, MAX_TEXT)?,
                editorial_text("checks", checks, MAX_TEXT)?
            )),
            _ => Err("request: provide either body or both summary and checks".into()),
        }
    }
}

fn editorial_text(field: &str, text: &str, limit: usize) -> Result<String, String> {
    if text.trim().is_empty() || text.chars().count() > limit {
        return Err(format!(
            "request: {field} must be nonempty and at most {limit} characters"
        ));
    }
    Ok(text.replace("<!--", "&lt;!--"))
}

fn default_title(number: u64, ticket_title: &str) -> String {
    let ticket_title = ticket_title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if ticket_title.is_empty() {
        return format!("GH-{number}");
    }
    let title = format!("GH-{number} — {ticket_title}");
    if title.chars().count() <= MAX_TITLE {
        return title;
    }
    let end = title
        .char_indices()
        .nth(MAX_TITLE - 1)
        .expect("title exceeds limit")
        .0;
    format!("{}…", title[..end].trim_end())
}

impl Publisher {
    pub fn new(
        repository: &str,
        base: &str,
        token: String,
        tracker_token: &str,
    ) -> Result<Self, String> {
        Self::with_api(
            "https://api.github.com/",
            repository,
            base,
            token,
            tracker_token,
        )
    }

    pub fn with_api(
        api: &str,
        repository: &str,
        base: &str,
        token: String,
        tracker_token: &str,
    ) -> Result<Self, String> {
        if token.is_empty()
            || token == tracker_token
            || !token.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err("GitHub publication requires a dedicated credential".into());
        }
        let (owner, name) = repository_parts(repository).ok_or("invalid publication repository")?;
        let base_root = base.split_once('/').map_or(base, |(root, _)| root);
        if base.starts_with("refs/")
            || base_root.eq_ignore_ascii_case(BRANCH_NAMESPACE)
            || !std::process::Command::new("git")
                .env_clear()
                .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
                .args(["check-ref-format", &format!("refs/heads/{base}")])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        {
            return Err("invalid GitHub publication base branch".into());
        }
        let mut api_repo = Url::parse(api).map_err(|_| "invalid GitHub API URL")?;
        api_repo
            .path_segments_mut()
            .map_err(|_| "invalid GitHub API URL")?
            .pop_if_empty()
            .extend(["repos", owner, name]);
        let token: Arc<str> = token.into();
        let api = Arc::new(GitHubHttp {
            client: http_client()?,
            token: token.clone(),
            limit: Mutex::default(),
        });
        Ok(Self {
            policy: None,
            registry: None,
            binding: None,
            source: None,
            repository: repository.into(),
            tracker_repository: repository.into(),
            branch_prefix: BRANCH_NAMESPACE.into(),
            base: base.into(),
            api_tracker: api_repo.clone(),
            api_repo,
            remote: format!("https://github.com/{repository}.git"),
            token,
            tracker_token: tracker_token.into(),
            additional_log_secrets: Vec::new(),
            api,
            review: None,
            blocked: None,
            project_active_states: Vec::new(),
            project_terminal_states: Vec::new(),
            fork: None,
        })
    }

    pub fn with_head_repository(
        mut self,
        repository: &str,
        token: Option<String>,
    ) -> Result<Self, String> {
        if repository.eq_ignore_ascii_case(&self.repository) {
            if token.is_some() {
                return Err(
                    "GitHub head credential is only used for a distinct head repository".into(),
                );
            }
            self.fork = None;
            return Ok(self);
        }
        let (owner, name) = repository_parts(repository).ok_or("invalid GitHub head repository")?;
        let token = match token {
            None => self.token.clone(),
            Some(token) => {
                if token.is_empty()
                    || token == self.tracker_token
                    || !token.bytes().all(|byte| byte.is_ascii_graphic())
                {
                    return Err("GitHub head repository requires a dedicated credential".into());
                }
                Arc::<str>::from(token)
            }
        };
        if !self
            .additional_log_secrets
            .iter()
            .any(|secret| secret == token.as_ref())
            && token.as_ref() != self.token.as_ref()
        {
            self.additional_log_secrets.push(token.to_string());
        }
        let mut api_repo = self.api_repo.clone();
        api_repo
            .path_segments_mut()
            .expect("HTTP base URL")
            .pop()
            .pop()
            .extend([owner, name]);
        let api = Arc::new(GitHubHttp {
            client: http_client()?,
            token: token.clone(),
            limit: Mutex::default(),
        });
        self.fork = Some(HeadRepository {
            repository: repository.into(),
            api_repo,
            remote: format!("https://github.com/{repository}.git"),
            token,
            api,
        });
        Ok(self)
    }

    pub fn with_tracker_repository(mut self, repository: &str) -> Result<Self, String> {
        let (owner, name) = repository_parts(repository).ok_or("invalid tracker repository")?;
        self.tracker_repository = repository.into();
        self.api_tracker = self.api_repo.clone();
        self.api_tracker
            .path_segments_mut()
            .expect("HTTP base URL")
            .pop()
            .pop()
            .extend([owner, name]);
        self.branch_prefix = if self.has_separate_tracker() {
            // Dots can form invalid Git ref components. Percent is absent from repository names.
            let tracker = repository.to_ascii_lowercase().replace('.', "%2e");
            format!("{BRANCH_NAMESPACE}/tracker/{tracker}")
        } else {
            BRANCH_NAMESPACE.into()
        };
        Ok(self)
    }

    fn has_separate_tracker(&self) -> bool {
        !self
            .repository
            .eq_ignore_ascii_case(&self.tracker_repository)
    }

    fn branch(&self, issue: u64) -> String {
        self.source
            .clone()
            .unwrap_or_else(|| self.legacy_branch(issue))
    }

    fn head_name(&self) -> &str {
        self.fork
            .as_ref()
            .map(|fork| fork.repository.as_str())
            .unwrap_or(&self.repository)
    }

    pub(super) fn fork_ci_limit(&self) -> Option<&'static str> {
        self.fork.is_some().then_some(FORK_CI_LIMIT)
    }

    fn issue_link(&self, issue: u64) -> String {
        format!(
            "Issue: https://github.com/{}/issues/{issue}",
            self.tracker_repository
        )
    }

    pub fn with_review(mut self, review: GitHubReviewSettings) -> Self {
        self.review = Some(review);
        self
    }

    pub fn with_log_secrets(mut self, secrets: impl IntoIterator<Item = String>) -> Self {
        self.additional_log_secrets.extend(secrets);
        self
    }

    pub fn with_blocked(mut self, blocked: GitHubBlockedSettings) -> Self {
        self.blocked = Some(blocked);
        self
    }

    pub fn with_project_states(
        mut self,
        active_states: Vec<String>,
        terminal_states: Vec<String>,
    ) -> Self {
        self.project_active_states = active_states;
        self.project_terminal_states = terminal_states;
        self
    }

    pub(super) async fn graphql(&self, query: &str, variables: Value) -> Result<Value, String> {
        let response = self
            .api
            .request(
                Method::POST,
                self.api_repo.join("/graphql").expect("GitHub API origin"),
                Some(json!({"query": query, "variables": variables})),
            )
            .await?;
        if !response["errors"].is_null() || !response["data"].is_object() {
            return Err("invalid or unsuccessful GitHub GraphQL response".into());
        }
        Ok(response["data"].clone())
    }

    pub(super) async fn read_project_status(
        &self,
        ticket: &Ticket,
    ) -> Result<ProjectItemStatus, String> {
        let reference = ticket
            .native_ref
            .as_ref()
            .ok_or("project item metadata missing")?;
        let project_id = reference["project_id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("project_id missing from ticket metadata")?
            .to_owned();
        let item_id = reference["project_item_id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("project_item_id missing from ticket metadata")?
            .to_owned();
        let field_id = reference["status_field_id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("status_field_id missing from ticket metadata")?
            .to_owned();
        let query = "query($projectId: ID!, $itemId: ID!) { \
            project: node(id: $projectId) { \
                ... on ProjectV2 { \
                    id \
                    fields(first: 100) { \
                        nodes { \
                            __typename \
                            ... on ProjectV2SingleSelectField { \
                                id \
                                options { id name } \
                            } \
                        } \
                    } \
                } \
            } \
            item: node(id: $itemId) { \
                ... on ProjectV2Item { \
                    id \
                    isArchived \
                    project { id } \
                    fieldValues(first: 100) { \
                        nodes { \
                            __typename \
                            ... on ProjectV2ItemFieldSingleSelectValue { \
                                name \
                                optionId \
                                field { ... on ProjectV2SingleSelectField { id } } \
                            } \
                        } \
                    } \
                } \
            } \
        }";
        let data = self
            .graphql(query, json!({"projectId": project_id, "itemId": item_id}))
            .await?;
        let project = &data["project"];
        if project["id"].as_str() != Some(project_id.as_str()) {
            return Err("GitHub Project not found".into());
        }
        let item = &data["item"];
        if item["id"].as_str() != Some(item_id.as_str())
            || item["isArchived"].as_bool() == Some(true)
            || item["project"]["id"].as_str() != Some(project_id.as_str())
        {
            return Err("GitHub Project item not found or archived".into());
        }
        let field = project["fields"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|node| {
                node["__typename"].as_str() == Some("ProjectV2SingleSelectField")
                    && node["id"].as_str() == Some(field_id.as_str())
            })
            .ok_or("GitHub Project status field not found")?;
        let options: Vec<(String, String)> = field["options"]
            .as_array()
            .ok_or("GitHub Project status field not found")?
            .iter()
            .filter_map(|opt| {
                Some((
                    opt["id"].as_str()?.to_owned(),
                    opt["name"].as_str()?.to_owned(),
                ))
            })
            .collect();
        let current_status = item["fieldValues"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|value| {
                if value["__typename"].as_str() == Some("ProjectV2ItemFieldSingleSelectValue")
                    && value["field"]["id"].as_str() == Some(field_id.as_str())
                {
                    value["name"].as_str().map(str::to_owned)
                } else {
                    None
                }
            });
        Ok(ProjectItemStatus {
            project_id,
            item_id,
            field_id,
            current_status,
            options,
        })
    }

    pub(super) async fn update_project_item_status(
        &self,
        ticket: &Ticket,
        target_status: &str,
        require_non_terminal: bool,
    ) -> Result<(), String> {
        let state = self.read_project_status(ticket).await?;
        self.apply_project_item_status(&state, target_status, require_non_terminal)
            .await
    }

    pub(super) async fn apply_project_item_status(
        &self,
        state: &ProjectItemStatus,
        target_status: &str,
        require_non_terminal: bool,
    ) -> Result<(), String> {
        let target_norm = crate::tracker::normalized(target_status);
        let option_id = state
            .options
            .iter()
            .find(|(_, name)| crate::tracker::normalized(name) == target_norm)
            .map(|(id, _)| id.as_str())
            .ok_or_else(|| format!("status option not found: {target_status}"))?;
        if let Some(current) = state.current_status.as_deref() {
            let current_norm = crate::tracker::normalized(current);
            if current_norm == target_norm {
                return Ok(());
            }
            if require_non_terminal && self.project_terminal_states.contains(&current_norm) {
                return Err("project item is already in a terminal state".into());
            }
        }
        let mutation = "mutation($projectId: ID!, $itemId: ID!, $fieldId: ID!, $optionId: String!) { \
            updateProjectV2ItemFieldValue(input: { \
                projectId: $projectId \
                itemId: $itemId \
                fieldId: $fieldId \
                value: { singleSelectOptionId: $optionId } \
            }) { \
                projectV2Item { id } \
            } \
        }";
        let data = self
            .graphql(
                mutation,
                json!({
                    "projectId": state.project_id,
                    "itemId": state.item_id,
                    "fieldId": state.field_id,
                    "optionId": option_id,
                }),
            )
            .await?;
        if data["updateProjectV2ItemFieldValue"]["projectV2Item"]["id"].as_str()
            != Some(state.item_id.as_str())
        {
            return Err("invalid or unsuccessful GitHub GraphQL response".into());
        }
        Ok(())
    }

    pub fn review_enabled(&self) -> bool {
        self.review.is_some()
    }

    pub fn tool_spec() -> Value {
        let text = json!({"type": "string", "minLength": 1, "maxLength": MAX_TEXT});
        json!({
            "type": "function",
            "name": TOOL_NAME,
            "description": "Supply only target to fetch an authorized branch into refs/remotes/meloetta/<target> without publishing. Supply source and target branches to publish this ticket's HEAD, or register an existing PR with source, target, commit and pull_number only. Follow the repository workflow for the title and Markdown body. Supply either body or both summary and checks. Set draft to true when full validation is deferred to CI.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source":{"type":"string","description":"Workflow source branch"},
                    "target":{"type":"string","description":"Workflow target branch"},
                    "pull_number":{"type":"integer","minimum":1,"description":"Register an existing GitHub PR without pushing. Requires the issue and commit section."},
                    "commit": {"type": "string", "pattern": "^[0-9a-f]{40}$"},
                    "title": {
                        "type": "string", "minLength": 1, "maxLength": MAX_TITLE,
                        "pattern": r"^[^\n\r\u000B\u000C\u0085\u2028\u2029]+$",
                        "description": "Descriptive, nonblank pull request title. When omitted, derive it from the ticket on creation or keep the existing title on update."
                    },
                    "body": {
                        "type": "string", "minLength": 1, "maxLength": MAX_BODY,
                        "description": "Nonblank editorial Markdown following the repository workflow or pull request template."
                    },
                    "summary": text,
                    "checks": text,
                    "draft": {"type": "boolean"}
                },
                "required": ["target"],
                "oneOf": [
                    {"maxProperties":1},
                    {"required":["source","commit","pull_number"],"not":{"anyOf":[
                        {"required":["title"]},{"required":["draft"]},{"required":["body"]},
                        {"required":["summary"]},{"required":["checks"]}
                    ]}},
                    {"required": ["source","commit","body"], "not": {"anyOf": [
                        {"required": ["summary"]}, {"required": ["checks"]}, {"required":["pull_number"]}
                    ]}},
                    {"required": ["source","commit","summary", "checks"], "not": {"anyOf":[
                        {"required": ["body"]},{"required":["pull_number"]}
                    ]}}
                ],
                "additionalProperties": false
            }
        })
    }

    pub async fn publish(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        arguments: &Value,
    ) -> Result<crate::agent::ReviewTarget, String> {
        let issue = ticket_number(ticket)?;
        let request = Publication::deserialize(arguments)
            .map_err(|_| "request: expected string fields source, target, commit, title, body, summary and checks, positive pull_number and boolean draft")?;
        if request.pull_number.is_some() && arguments.get("draft").is_some() {
            return Err("request: draft is unavailable for registration".into());
        }
        let mut scope = self.resume(issue)?;
        match (request.source, request.target) {
            (Some(source), Some(target)) => scope.select(issue, source, target)?,
            (None, None)
                if request.pull_number.is_none()
                    && (self.policy.is_none() || scope.binding.is_some()) => {}
            _ => return Err("request: supply source and target".into()),
        }
        // During migration a workflow may allow both old and new names.
        // Never create a second PR when the original has not yet been imported.
        if scope.binding.is_none()
            && scope.branch(issue) != self.legacy_branch(issue)
            && self.can_lookup(issue)
            && let Some(number) = self.find_pull(&self.legacy_branch(issue), issue).await?
        {
            return Err(format!(
                "request: resume existing publication {}",
                self.pull_url(number)
            ));
        }
        let result = scope.publish_in_scope(ticket, cwd, &request).await;
        if let Ok(number) = &result {
            scope.save(issue, Some(*number), request.commit)?;
        }
        match &result {
            Ok(number) => tracing::info!(event = "publication_ready", issue_id = %ticket.id,
                issue_identifier = %ticket.identifier, url = %self.pull_url(*number)),
            Err(error) => tracing::warn!(event = "publication_failed", issue_id = %ticket.id,
                issue_identifier = %ticket.identifier, %error),
        }
        result.map(|number| crate::agent::ReviewTarget {
            number,
            pull_url: self.pull_url(number),
            commit: arguments["commit"]
                .as_str()
                .expect("verified publication SHA")
                .into(),
        })
    }

    async fn publish_in_scope(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        request: &Publication<'_>,
    ) -> Result<u64, String> {
        let number = ticket_number(ticket)?;
        if !valid_sha(request.commit) {
            return Err("request: commit must be a full lowercase SHA".into());
        }
        if request.title.is_some_and(|title| {
            title.trim().is_empty()
                || title.chars().count() > MAX_TITLE
                || title.contains([
                    '\n', '\r', '\x0b', '\x0c', '\u{0085}', '\u{2028}', '\u{2029}',
                ])
        }) {
            return Err(format!(
                "request: title must be nonempty, single-line and at most {MAX_TITLE} characters"
            ));
        }
        if let Some(pull_number) = request.pull_number {
            if pull_number == 0
                || request.title.is_some()
                || request.body.is_some()
                || request.summary.is_some()
                || request.checks.is_some()
                || request.draft
            {
                return Err(
                    "request: registration takes only source, target, commit and pull_number"
                        .into(),
                );
            }
            if git_head(cwd).await?.trim() != request.commit {
                return Err("workspace: requested commit is not the current HEAD".into());
            }
            self.validate_destination().await?;
            self.refresh_target(cwd, &self.base, None).await?;
            let pull = self
                .api
                .request(
                    Method::GET,
                    self.url(&["pulls", &pull_number.to_string()]),
                    None,
                )
                .await?;
            if self.pull_number(&pull, &self.branch(number)) != Some(pull_number) {
                return Err("register: unexpected pull request".into());
            }
            self.require_review_issue(&pull, number)?;
            review::require_published_commit(&pull, request.commit)?;
            return Ok(pull_number);
        }
        let editorial_body = request.editorial_body()?;
        let head = git_head(cwd).await?;
        if head.trim() != request.commit {
            return Err("workspace: requested commit is not the current HEAD".into());
        }
        self.validate_destination().await?;
        self.refresh_target(cwd, &self.base, None).await?;
        let branch = self.branch(number);
        let existing = self.find_pull(&branch, number).await?;
        let require_draft = request.draft && !self.review_enabled();
        if let Some(pull_number) = existing.filter(|_| {
            require_draft
                || self.review_enabled()
                || self.has_separate_tracker()
                || self.registry.is_some()
        }) {
            let pull = self
                .api
                .request(
                    Method::GET,
                    self.url(&["pulls", &pull_number.to_string()]),
                    None,
                )
                .await
                .map_err(|error| format!("read_pr: {error}"))?;
            if (self.review_enabled() || self.has_separate_tracker() || self.registry.is_some())
                && self.pull_number(&pull, &branch) != Some(pull_number)
            {
                return Err(
                    "update_pr: pull request is outside the configured destination or is closed"
                        .into(),
                );
            }
            if require_draft
                && (self.pull_number(&pull, &branch) != Some(pull_number) || pull["draft"] != true)
            {
                return Err(
                    "read_pr: cannot publish pending checks to a non-draft pull request".into(),
                );
            }
            self.check_existing_issue(&pull, number)?;
        }
        if self.binding.is_none() {
            self.save(number, existing, request.commit)?;
        }
        self.push(cwd, request.commit, &branch).await?;
        let validation_status = if self.review_enabled() {
            "CI requise avant la remise en revue."
        } else if request.draft {
            "Validation complète en attente de la CI."
        } else {
            "Vérifications requises terminées."
        };
        let review = format!(
            "{REVIEW_START}\n{}\n\nCommit: `{}`\n\n{validation_status}\n\n{editorial_body}\n{REVIEW_END}",
            self.issue_link(number),
            request.commit
        );
        if let Some(pull_number) = existing {
            return self
                .reuse_pull(
                    pull_number,
                    number,
                    request.commit,
                    &review,
                    request.title,
                    require_draft,
                )
                .await;
        }
        let (head, head_repo) = pull_head(&self.repository, self.head_name(), &branch);
        let mut payload = json!({
            "title": request.title.map_or_else(|| default_title(number, &ticket.title), str::to_owned),
            "body": review,
            "head": head,
            "base": self.base,
            "draft": request.draft || self.review_enabled()
        });
        if let Some(head_repo) = head_repo {
            // Required when both repositories belong to the same owner. GitHub expects the
            // repository name, while `head` already carries `owner:branch`.
            payload["head_repo"] = json!(head_repo);
        }
        let pull = match self
            .api
            .request(Method::POST, self.url(&["pulls"]), Some(payload))
            .await
        {
            Ok(pull) => pull,
            Err(error) => {
                if let Ok(Some(pull_number)) = self.find_pull(&branch, number).await {
                    return self
                        .reuse_pull(
                            pull_number,
                            number,
                            request.commit,
                            &review,
                            request.title,
                            require_draft,
                        )
                        .await;
                }
                return Err(format!("create_pr: {error}"));
            }
        };
        self.check_existing_issue(&pull, number)?;
        let number = self
            .pull_number(&pull, &branch)
            .ok_or("create_pr: unexpected GitHub pull request")?;
        if (request.draft || self.review_enabled()) && pull["draft"] != true {
            return Err("create_pr: expected a draft pull request".into());
        }
        if pull["head"]["sha"] != request.commit {
            return Err("create_pr: pull request does not point to the requested commit".into());
        }
        Ok(number)
    }

    fn url(&self, parts: &[&str]) -> Url {
        append_path(&self.api_repo, parts)
    }

    fn tracker_url(&self, parts: &[&str]) -> Url {
        append_path(&self.api_tracker, parts)
    }

    fn check_existing_issue(&self, pull: &Value, issue: u64) -> Result<(), String> {
        if self.branch(issue) == self.legacy_branch(issue)
            && !self.has_separate_tracker()
            && review::review_section(pull).is_none()
        {
            // Existing single-repository publications may predate the managed section.
            return Ok(());
        }
        self.require_review_issue(pull, issue)
    }

    async fn validate_destination(&self) -> Result<(), String> {
        let repository = self
            .api
            .request(Method::GET, self.api_repo.clone(), None)
            .await
            .map_err(|error| format!("destination: {error}"))?;
        if !self.matches_repository(&repository) {
            return Err("destination: GitHub returned a different repository".into());
        }
        if let Some(fork) = &self.fork {
            let head = fork
                .api
                .request(Method::GET, fork.api_repo.clone(), None)
                .await
                .map_err(|error| format!("destination: {error}"))?;
            if !matches_full_name(&head, &fork.repository) {
                return Err("destination: GitHub returned a different head repository".into());
            }
            // `source.id` is the root of the fork network. A repository that is not a fork is its own root.
            if network_root(&repository)? != network_root(&head)? {
                return Err(
                    "destination: head repository is outside the configured fork network".into(),
                );
            }
        }
        let base = self
            .api
            .request(Method::GET, self.url(&["branches", &self.base]), None)
            .await
            .map_err(|error| format!("destination: {error}"))?;
        if base["name"] != self.base {
            return Err("destination: GitHub returned a different base branch".into());
        }
        Ok(())
    }

    fn matches_repository(&self, value: &Value) -> bool {
        matches_full_name(value, &self.repository)
    }

    fn matches_head_repository(&self, value: &Value) -> bool {
        matches_full_name(value, self.head_name())
    }

    async fn find_pull(&self, branch: &str, issue: u64) -> Result<Option<u64>, String> {
        // A known number is authoritative. Callers re-read and validate it before use.
        if let Some(number) = self.binding.as_ref().and_then(|b| b.number) {
            return Ok(Some(number));
        }
        let owner = self
            .head_name()
            .split_once('/')
            .expect("validated repository")
            .0;
        let mut url = self.url(&["pulls"]);
        let state = if self.review_enabled() || self.registry.is_some() {
            "all"
        } else {
            "open"
        };
        url.query_pairs_mut()
            .extend_pairs([("state", state), ("head", &format!("{owner}:{branch}"))]);
        let pulls = self
            .api
            .request(Method::GET, url, None)
            .await
            .map_err(|error| format!("find_pr: {error}"))?;
        match pulls.as_array().map(Vec::as_slice) {
            Some([]) => Ok(None),
            Some([pull]) => {
                let number = self.scoped_pull_number(pull, branch).ok_or(
                    "find_pr: existing pull request is outside the configured destination",
                )?;
                if pull["state"] != "open" {
                    return Err(format!(
                        "find_pr: {} is closed or merged",
                        self.pull_url(number)
                    ));
                }
                self.check_existing_issue(pull, issue)?;
                Ok(Some(number))
            }
            _ => Err("find_pr: ambiguous GitHub pull request response".into()),
        }
    }

    async fn reuse_pull(
        &self,
        number: u64,
        issue: u64,
        commit: &str,
        review: &str,
        title: Option<&str>,
        draft: bool,
    ) -> Result<u64, String> {
        let branch = self.branch(issue);
        let url = self.url(&["pulls", &number.to_string()]);
        let pull = self
            .api
            .request(Method::GET, url.clone(), None)
            .await
            .map_err(|error| format!("update_pr: cannot refresh pull request: {error}"))?;
        if self.pull_number(&pull, &branch) != Some(number) {
            return Err("update_pr: pull request is outside the configured destination".into());
        }
        self.check_existing_issue(&pull, issue)?;
        if draft && pull["draft"] != true {
            return Err("update_pr: expected a draft pull request".into());
        }
        let unexpected_head = "update_pr: pull request does not point to the requested commit";
        if pull["head"]["sha"] != commit {
            return Err(unexpected_head.into());
        }
        let previous_body = match pull.get("body") {
            Some(Value::String(body)) => body.as_str(),
            Some(Value::Null) => "",
            _ => return Err("update_pr: invalid pull request description".into()),
        };
        let section = previous_body
            .rsplit_once(REVIEW_START)
            .and_then(|(before, rest)| {
                rest.split_once(REVIEW_END)
                    .map(|(_, after)| (before, after))
            });
        let body = match section {
            Some((before, after)) => format!("{before}{review}{after}"),
            None if previous_body.is_empty() => review.to_owned(),
            None => format!("{previous_body}\n\n{review}"),
        };
        let mut changes = serde_json::Map::new();
        if body != previous_body {
            changes.insert("body".into(), json!(body));
        }
        if let Some(title) = title.filter(|title| Some(*title) != pull["title"].as_str()) {
            changes.insert("title".into(), json!(title));
        }
        if !changes.is_empty() {
            let updated = self
                .api
                .request(Method::PATCH, url, Some(Value::Object(changes)))
                .await
                .map_err(|error| format!("update_pr: {error}"))?;
            if self.pull_number(&updated, &branch) != Some(number) {
                return Err("update_pr: unexpected GitHub pull request".into());
            }
            self.check_existing_issue(&updated, issue)?;
            if updated["head"]["sha"] != commit {
                return Err(unexpected_head.into());
            }
        }
        Ok(number)
    }

    fn pull_number(&self, pull: &Value, branch: &str) -> Option<u64> {
        self.scoped_pull_number(pull, branch)
            .filter(|_| pull["state"] == "open")
    }

    fn scoped_pull_number(&self, pull: &Value, branch: &str) -> Option<u64> {
        pull["number"].as_u64().filter(|number| {
            *number > 0
                && self
                    .binding
                    .as_ref()
                    .and_then(|b| b.number)
                    .is_none_or(|n| n == *number)
                && pull["head"]["ref"] == branch
                && pull["base"]["ref"] == self.base
                && self.matches_head_repository(&pull["head"]["repo"])
                && self.matches_repository(&pull["base"]["repo"])
        })
    }

    pub async fn pull_closed(&self, url: &str) -> Result<bool, String> {
        // Never send credentials to an address from a restored snapshot.
        let Some(number) = url
            .rsplit('/')
            .next()
            .and_then(|n| n.parse::<u64>().ok())
            .filter(|&n| n > 0 && url == self.pull_url(n))
        else {
            return Ok(false);
        };
        let pull = self
            .api
            .request(Method::GET, self.url(&["pulls", &number.to_string()]), None)
            .await?;
        Ok(pull["number"] == number && (pull["state"] == "closed" || pull["merged"] == true))
    }

    fn pull_url(&self, number: u64) -> String {
        format!("https://github.com/{}/pull/{number}", self.repository)
    }

    async fn push(&self, cwd: &Path, commit: &str, branch: &str) -> Result<(), String> {
        let staging = isolated_git(cwd).await?;
        let dir = staging.path();
        git_status(
            git(dir)
                .args([
                    "fetch",
                    "--no-tags",
                    "--no-recurse-submodules",
                    "--no-auto-gc",
                    "--",
                ])
                .arg(cwd)
                .arg(commit),
            "workspace: cannot copy the validated commit into the isolated repository",
        )
        .await?;
        let (remote, token) = match &self.fork {
            Some(fork) => (fork.remote.as_str(), fork.token.as_ref()),
            None => (self.remote.as_str(), self.token.as_ref()),
        };
        git_status(
            authenticated_git(dir, token)
                .args(["push", "--no-verify", "--no-follow-tags", "--"])
                .arg(remote)
                .arg(format!("{commit}:refs/heads/{branch}")),
            "push: Git rejected the update or the transport failed",
        )
        .await
    }

    async fn prepare_target(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        args: &Value,
    ) -> Result<String, String> {
        let target = args["target"]
            .as_str()
            .ok_or("request: expected target branch")?;
        self.resume(ticket_number(ticket)?)?
            .refresh_target(cwd, target, None)
            .await
    }

    pub async fn sync_review_base(
        &self,
        cwd: &Path,
        conflict: &MergeConflict,
    ) -> Result<String, String> {
        if !valid_sha(&conflict.base_sha) {
            return Err("fetch_base: invalid pull request base".into());
        }
        self.refresh_target(cwd, &conflict.base, Some(&conflict.base_sha))
            .await
    }

    async fn refresh_target(
        &self,
        cwd: &Path,
        target: &str,
        observed: Option<&str>,
    ) -> Result<String, String> {
        if !self.allows_target(target) {
            return Err("request: target outside publication scope or changed association".into());
        }
        let staging = isolated_git(cwd).await?;
        let dir = staging.path();
        let base = format!("refs/heads/{target}");
        self.fetch_base(dir, &base).await?;
        if let Some(sha) = observed {
            git_status(
                git(dir).args(["merge-base", "--is-ancestor", sha, &base]),
                "fetch_base: remote base no longer contains the observed commit",
            )
            .await?;
        }
        let local = format!("refs/remotes/meloetta/{target}");
        import_base(cwd, dir, &base, &local).await?;
        Ok(local)
    }

    async fn fetch_base(&self, dir: &Path, base: &str) -> Result<(), String> {
        git_status(
            self.authenticated_git(dir)
                .args([
                    "fetch",
                    "--no-tags",
                    "--no-recurse-submodules",
                    "--no-auto-gc",
                    "--",
                ])
                .arg(&self.remote)
                .arg(format!("{base}:{base}")),
            "fetch_base: Git could not retrieve the remote base branch",
        )
        .await
    }

    fn authenticated_git(&self, dir: &Path) -> Command {
        authenticated_git(dir, &self.token)
    }
}

fn authenticated_git(dir: &Path, token: &str) -> Command {
    let mut command = git(dir);
    command
        .args([
            "-c",
            "http.followRedirects=false",
            "-c",
            "http.lowSpeedLimit=1",
            "-c",
            "http.lowSpeedTime=10",
            "-c",
            "credential.helper=",
            "-c",
            GIT_CREDENTIAL_HELPER,
        ])
        .env(GIT_CREDENTIAL_ENV, token);
    command
}

fn matches_full_name(value: &Value, repository: &str) -> bool {
    value["full_name"]
        .as_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(repository))
}

fn network_root(repository: &Value) -> Result<u64, String> {
    let fork = repository["fork"]
        .as_bool()
        .ok_or_else(|| "destination: GitHub repository network is incomplete".to_owned())?;
    let id = if fork {
        repository["source"]["id"].as_u64()
    } else {
        repository["id"].as_u64()
    };
    id.filter(|id| *id > 0)
        .ok_or_else(|| "destination: GitHub repository network is incomplete".to_owned())
}

pub(super) fn pull_head<'a>(
    target: &str,
    head: &'a str,
    branch: &str,
) -> (String, Option<&'a str>) {
    if head.eq_ignore_ascii_case(target) {
        return (branch.to_owned(), None);
    }
    let (owner, name) = head.split_once('/').expect("validated head repository");
    let target_owner = target.split_once('/').expect("validated repository").0;
    let head_repo = owner.eq_ignore_ascii_case(target_owner).then_some(name);
    (format!("{owner}:{branch}"), head_repo)
}

fn append_path(base: &Url, parts: &[&str]) -> Url {
    let mut url = base.clone();
    url.path_segments_mut()
        .expect("HTTP base URL")
        .extend(parts);
    url
}

impl WorkspaceBaseSync for Publisher {
    fn sync<'a>(
        &'a self,
        path: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
            let parent = path.parent().ok_or("workspace: missing workspace root")?;
            let staging = isolated_git_in(parent).await?;
            let dir = staging.path();
            let base = format!("refs/heads/{}", self.base);
            self.fetch_base(dir, &base).await?;
            import_base(path, dir, &base, WORKSPACE_BASE_REF).await?;
            for target in self.targets().iter().filter(|t| !t.ends_with('*')) {
                let reference = format!("refs/heads/{target}");
                if reference != base {
                    self.fetch_base(dir, &reference).await?;
                }
                import_base(
                    path,
                    dir,
                    &reference,
                    &format!("refs/remotes/meloetta/{target}"),
                )
                .await?;
            }
            git_status(
                git(path).args([
                    "--git-dir=.git",
                    "reset",
                    "--hard",
                    "--no-recurse-submodules",
                    WORKSPACE_BASE_REF,
                ]),
                "fetch_base: cannot check out the base branch in the ticket copy",
            )
            .await
        })
    }
}

async fn import_base(cwd: &Path, dir: &Path, base: &str, local: &str) -> Result<(), String> {
    require_git_directory(cwd)?;
    // The ticket repository only participates in the local, unauthenticated transfer.
    git_status(
        git(cwd)
            .env("GIT_ALLOW_PROTOCOL", "file")
            .args([
                "--git-dir=.git",
                "fetch",
                "--no-write-fetch-head",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-auto-gc",
                "--refmap=",
                "--",
            ])
            .arg(dir)
            .arg(format!("+{base}:{local}")),
        "fetch_base: cannot import the base branch into the ticket copy",
    )
    .await
}

async fn isolated_git(cwd: &Path) -> Result<tempfile::TempDir, String> {
    let parent = std::env::temp_dir()
        .canonicalize()
        .map_err(|_| "workspace: cannot resolve isolated Git directory")?;
    if parent.starts_with(cwd) {
        return Err("workspace: isolated Git directory is inside the ticket copy".into());
    }
    isolated_git_in(&parent).await
}

async fn isolated_git_in(parent: &Path) -> Result<tempfile::TempDir, String> {
    let staging = tempfile::Builder::new()
        .prefix(".meloetta-git-")
        .tempdir_in(parent)
        .map_err(|_| "workspace: cannot create isolated Git directory")?;
    git_status(
        git(staging.path()).args(["init", "--bare", "--template="]),
        "workspace: cannot initialize isolated Git directory",
    )
    .await?;
    Ok(staging)
}

pub(super) fn ticket_number(ticket: &Ticket) -> Result<u64, String> {
    ticket
        .native_ref
        .as_ref()
        .and_then(|reference| reference["number"].as_u64())
        .filter(|number| *number > 0 && ticket.identifier == format!("GH-{number}"))
        .ok_or_else(|| "request: invalid GitHub ticket scope".into())
}

pub(super) fn ticket_issue_id(ticket: &Ticket) -> String {
    ticket
        .native_ref
        .as_ref()
        .and_then(|reference| {
            reference["issue_id"]
                .as_u64()
                .map(|id| id.to_string())
                .or_else(|| reference["issue_id"].as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| ticket.id.clone())
}

fn valid_sha(sha: &str) -> bool {
    sha.len() == 40
        && sha
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn git(cwd: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(cwd)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["--no-replace-objects", "-c", "core.hooksPath=/dev/null"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    for name in ["PATH", "SSL_CERT_FILE", "SSL_CERT_DIR", "GIT_SSL_CAINFO"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

fn require_git_directory(cwd: &Path) -> Result<(), String> {
    if !std::fs::symlink_metadata(cwd.join(".git")).is_ok_and(|meta| meta.is_dir()) {
        return Err("workspace: expected the ticket Git directory".into());
    }
    Ok(())
}

async fn git_head(cwd: &Path) -> Result<String, String> {
    require_git_directory(cwd)?;
    let mut command = git(cwd);
    let output = timeout(
        Duration::from_secs(10),
        command
            .arg("--git-dir=.git")
            .args(["rev-parse", "--verify", "HEAD^{commit}"])
            .stdout(Stdio::piped())
            .output(),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .filter(|output| output.status.success())
    .ok_or("workspace: cannot resolve the current HEAD")?;
    String::from_utf8(output.stdout).map_err(|_| "workspace: invalid Git output".into())
}

async fn git_status(command: &mut Command, reason: &'static str) -> Result<(), String> {
    timeout(Duration::from_secs(60), command.status())
        .await
        .ok()
        .and_then(Result::ok)
        .filter(|status| status.success())
        .map(|_| ())
        .ok_or_else(|| reason.into())
}

#[cfg(test)]
mod tests;
