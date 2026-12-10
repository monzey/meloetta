use super::{http_client, rate_limit_delay};
use crate::{tracker::Ticket, workflow::GitHubReviewSettings};
use reqwest::{Client, Method, StatusCode, Url, header::HeaderMap};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, pin::Pin, process::Stdio, sync::Arc, time::Duration};
use tokio::{
    process::Command,
    sync::Mutex,
    time::{Instant, timeout},
};

pub const TOKEN_ENV: &str = "MELOETTA_GITHUB_PUBLISH_TOKEN";
pub const TOOL_NAME: &str = "github_publish";
pub use review::{FEEDBACK_TOOL, HANDOFF_TOOL};
const BRANCH_NAMESPACE: &str = "meloetta";
const MAX_TEXT: usize = 4000;
const REVIEW_START: &str = "<!-- meloetta:review -->";
const REVIEW_END: &str = "<!-- /meloetta:review -->";
const GIT_CREDENTIAL_ENV: &str = "MELOETTA_GIT_PUSH_CREDENTIAL";
const GIT_CREDENTIAL_HELPER: &str = "credential.helper=!f() { if [ \"$1\" = get ]; then printf 'username=x-access-token\\npassword=%s\\n' \"$MELOETTA_GIT_PUSH_CREDENTIAL\"; fi; }; f";

mod review;
mod session;
pub(crate) use session::PublicationSession;

pub struct Publisher {
    repository: String,
    base: String,
    api_repo: Url,
    remote: String,
    token: Arc<str>,
    api: Arc<dyn Api>,
    review: Option<GitHubReviewSettings>,
}

type ApiResult<'a> = Pin<Box<dyn Future<Output = Result<Value, String>> + Send + 'a>>;

trait Api: Send + Sync {
    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_>;
}

struct GitHubHttp {
    client: Client,
    token: Arc<str>,
    limit: Mutex<PublicationRateLimit>,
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
            let mut request = self
                .client
                .request(method, url)
                .bearer_auth(&*self.token)
                .header("User-Agent", "meloetta")
                .header("Accept", "application/vnd.github+json");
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication<'a> {
    commit: &'a str,
    summary: &'a str,
    checks: &'a str,
    #[serde(default)]
    draft: bool,
}

impl Publisher {
    pub fn new(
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
        let (owner, name) = repository
            .split_once('/')
            .ok_or("invalid publication repository")?;
        if ![owner, name]
            .into_iter()
            .all(crate::workflow::valid_segment)
        {
            return Err("invalid publication repository".into());
        }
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
        let mut api_repo = Url::parse("https://api.github.com/").expect("fixed GitHub API URL");
        api_repo
            .path_segments_mut()
            .expect("HTTP base URL")
            .pop_if_empty()
            .extend(["repos", owner, name]);
        let token: Arc<str> = token.into();
        let api = Arc::new(GitHubHttp {
            client: http_client()?,
            token: token.clone(),
            limit: Mutex::default(),
        });
        Ok(Self {
            repository: repository.into(),
            base: base.into(),
            api_repo,
            remote: format!("https://github.com/{repository}.git"),
            token,
            api,
            review: None,
        })
    }

    pub fn with_review(mut self, review: GitHubReviewSettings) -> Self {
        self.review = Some(review);
        self
    }

    pub fn review_enabled(&self) -> bool {
        self.review.is_some()
    }

    pub fn tool_spec() -> Value {
        let text = json!({"type": "string", "minLength": 1, "maxLength": MAX_TEXT});
        json!({
            "type": "function",
            "name": TOOL_NAME,
            "description": "Publish the current HEAD of this ticket's workspace and open or recover its GitHub pull request. Follow the workflow's validation rules. Set draft to true when full validation is deferred to CI.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "commit": {"type": "string", "pattern": "^[0-9a-f]{40}$"},
                    "summary": text,
                    "checks": text,
                    "draft": {"type": "boolean"}
                },
                "required": ["commit", "summary", "checks"],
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
        let result = self.publish_in_scope(ticket, cwd, arguments).await;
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
        arguments: &Value,
    ) -> Result<u64, String> {
        let number = ticket_number(ticket)?;
        let request = Publication::deserialize(arguments)
            .map_err(|_| "request: expected commit, summary, checks and optional draft")?;
        if !valid_sha(request.commit)
            || [request.summary, request.checks]
                .into_iter()
                .any(|text| text.trim().is_empty() || text.chars().count() > MAX_TEXT)
        {
            return Err("request: expected a full commit SHA and nonempty summary and checks within the tool limits".into());
        }
        let head = git_head(cwd).await?;
        if head.trim() != request.commit {
            return Err("workspace: requested commit is not the current HEAD".into());
        }
        self.validate_destination().await?;
        let branch = format!("{BRANCH_NAMESPACE}/GH-{number}");
        let existing = self.find_pull(&branch).await?;
        let require_draft = request.draft && !self.review_enabled();
        if let Some(number) = existing.filter(|_| require_draft || self.review_enabled()) {
            let pull = self
                .api
                .request(Method::GET, self.url(&["pulls", &number.to_string()]), None)
                .await
                .map_err(|error| format!("read_pr: {error}"))?;
            if self.review_enabled() && self.pull_number(&pull, &branch) != Some(number) {
                return Err(
                    "update_pr: pull request is outside the configured destination or is closed"
                        .into(),
                );
            }
            if require_draft
                && (self.pull_number(&pull, &branch) != Some(number) || pull["draft"] != true)
            {
                return Err(
                    "read_pr: cannot publish pending checks to a non-draft pull request".into(),
                );
            }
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
            "{REVIEW_START}\nIssue: https://github.com/{}/issues/{number}\n\nCommit: `{}`\n\n{validation_status}\n\n## Résumé\n\n{}\n\n## Vérifications\n\n{}\n{REVIEW_END}",
            self.repository,
            request.commit,
            request.summary.replace("<!--", "&lt;!--"),
            request.checks.replace("<!--", "&lt;!--")
        );
        if let Some(number) = existing {
            return self
                .reuse_pull(number, &branch, request.commit, &review, require_draft)
                .await;
        }
        let payload = json!({
            "title": format!("GH-{number} — revue des changements"),
            "body": review,
            "head": branch,
            "base": self.base,
            "draft": request.draft || self.review_enabled()
        });
        let pull = match self
            .api
            .request(Method::POST, self.url(&["pulls"]), Some(payload))
            .await
        {
            Ok(pull) => pull,
            Err(error) => {
                if let Ok(Some(number)) = self.find_pull(&branch).await {
                    return self
                        .reuse_pull(number, &branch, request.commit, &review, require_draft)
                        .await;
                }
                return Err(format!("create_pr: {error}"));
            }
        };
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
        let mut url = self.api_repo.clone();
        url.path_segments_mut()
            .expect("HTTP base URL")
            .extend(parts);
        url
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
        value["full_name"]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(&self.repository))
    }

    async fn find_pull(&self, branch: &str) -> Result<Option<u64>, String> {
        let owner = self
            .repository
            .split_once('/')
            .expect("validated repository")
            .0;
        let mut url = self.url(&["pulls"]);
        let state = if self.review_enabled() { "all" } else { "open" };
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
                Ok(Some(number))
            }
            _ => Err("find_pr: ambiguous GitHub pull request response".into()),
        }
    }

    async fn reuse_pull(
        &self,
        number: u64,
        branch: &str,
        commit: &str,
        review: &str,
        draft: bool,
    ) -> Result<u64, String> {
        let url = self.url(&["pulls", &number.to_string()]);
        let pull = self
            .api
            .request(Method::GET, url.clone(), None)
            .await
            .map_err(|error| format!("update_pr: cannot refresh pull request: {error}"))?;
        if self.pull_number(&pull, branch) != Some(number) {
            return Err("update_pr: pull request is outside the configured destination".into());
        }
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
        if body != previous_body {
            let updated = self
                .api
                .request(Method::PATCH, url, Some(json!({"body": body})))
                .await
                .map_err(|error| format!("update_pr: {error}"))?;
            if self.pull_number(&updated, branch) != Some(number) {
                return Err("update_pr: unexpected GitHub pull request".into());
            }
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
                && pull["head"]["ref"] == branch
                && pull["base"]["ref"] == self.base
                && self.matches_repository(&pull["head"]["repo"])
                && self.matches_repository(&pull["base"]["repo"])
        })
    }

    fn pull_url(&self, number: u64) -> String {
        format!("https://github.com/{}/pull/{number}", self.repository)
    }

    async fn push(&self, cwd: &Path, commit: &str, branch: &str) -> Result<(), String> {
        let staging =
            tempfile::tempdir().map_err(|_| "workspace: cannot create isolated Git directory")?;
        let dir = staging
            .path()
            .canonicalize()
            .map_err(|_| "workspace: cannot resolve isolated Git directory")?;
        if dir.starts_with(cwd) {
            return Err("workspace: isolated Git directory is inside the ticket copy".into());
        }
        // Only the isolated repository can see the push credential.
        git_status(
            git(&dir).args(["init", "--bare", "--template="]),
            "workspace: cannot initialize isolated Git directory",
        )
        .await?;
        git_status(
            git(&dir)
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
        let mut command = git(&dir);
        command
            .args([
                "-c",
                "http.followRedirects=false",
                "-c",
                "http.lowSpeedLimit=1",
                "-c",
                "http.lowSpeedTime=10",
                "-c",
                GIT_CREDENTIAL_HELPER,
                "push",
                "--no-verify",
                "--no-follow-tags",
                "--",
            ])
            .arg(&self.remote)
            .arg(format!("{commit}:refs/heads/{branch}"))
            .env(GIT_CREDENTIAL_ENV, &*self.token);
        git_status(
            &mut command,
            "push: Git rejected the update or the transport failed",
        )
        .await
    }
}

fn ticket_number(ticket: &Ticket) -> Result<u64, String> {
    ticket
        .native_ref
        .as_ref()
        .and_then(|reference| reference["number"].as_u64())
        .filter(|number| *number > 0 && ticket.identifier == format!("GH-{number}"))
        .ok_or_else(|| "request: invalid GitHub ticket scope".into())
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

async fn git_head(cwd: &Path) -> Result<String, String> {
    let mut command = git(cwd);
    if !std::fs::symlink_metadata(cwd.join(".git")).is_ok_and(|meta| meta.is_dir()) {
        return Err("workspace: expected the ticket Git directory".into());
    }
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
