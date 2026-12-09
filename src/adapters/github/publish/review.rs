use super::{
    BRANCH_NAMESPACE, Publisher, REVIEW_END, REVIEW_START, git_head, ticket_number, valid_sha,
};
use crate::{
    agent::{CiStatus, ReviewObservation},
    tracker::{Ticket, normalized},
};
use reqwest::{Method, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path};
use time::OffsetDateTime;

pub const FEEDBACK_TOOL: &str = "github_review_feedback";
pub const HANDOFF_TOOL: &str = "github_handoff";

const SCOPE: &str = "number state baseRefName headRefName headRepository { nameWithOwner } repository { nameWithOwner }";
const PAGE_INFO: &str = "pageInfo { hasNextPage endCursor }";
const COMMENT: &str = "url body createdAt author { login }";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Handoff<'a> {
    commit: &'a str,
}

impl Publisher {
    pub fn review_tool_specs() -> [Value; 2] {
        [
            json!({
                "type": "function",
                "name": FEEDBACK_TOOL,
                "description": "Read the existing ticket pull request, submitted reviews, comments and unresolved review threads. A null pull_request means first publication.",
                "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
            }),
            json!({
                "type": "function",
                "name": HANDOFF_TOOL,
                "description": "Verify this ticket's published commit and required CI, mark its pull request ready, and remove its routing label. Retry with the same commit when necessary.",
                "inputSchema": {
                    "type": "object",
                    "properties": {"commit": {"type": "string", "pattern": "^[0-9a-f]{40}$"}},
                    "required": ["commit"],
                    "additionalProperties": false
                }
            }),
        ]
    }

    pub async fn handoff(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        args: &Value,
        mut observe: impl FnMut(ReviewObservation) + Send,
    ) -> Result<String, String> {
        let result = self.handoff_in_scope(ticket, cwd, args, &mut observe).await;
        match &result {
            Ok(url) => {
                tracing::info!(event = "review_ready", issue_id = %ticket.id, issue_identifier = %ticket.identifier, %url)
            }
            Err(error) => {
                tracing::warn!(event = "review_handoff_failed", issue_id = %ticket.id, issue_identifier = %ticket.identifier, %error)
            }
        }
        result
    }

    async fn handoff_in_scope(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        args: &Value,
        observe: &mut (impl FnMut(ReviewObservation) + Send),
    ) -> Result<String, String> {
        let review = self.review.as_ref().ok_or("request: review is disabled")?;
        let Handoff { commit } =
            Handoff::deserialize(args).map_err(|_| "request: expected the full commit SHA")?;
        if !valid_sha(commit) || git_head(cwd).await?.trim() != commit {
            return Err("workspace: requested commit is not the current HEAD".into());
        }
        let issue = ticket_number(ticket)?;
        let branch = format!("{BRANCH_NAMESPACE}/GH-{issue}");
        self.validate_destination().await?;
        let number = self
            .find_pull(&branch)
            .await?
            .ok_or("find_pr: no published pull request")?;
        let pull = self.read_review_pull(number, &branch).await?;
        require_published_commit(&pull, commit)?;
        let pull_url = self.pull_url(number);
        let observation = |awaiting_review, ci| ReviewObservation {
            pull_url: pull_url.clone(),
            commit: commit.into(),
            awaiting_review,
            ci,
        };
        observe(observation(true, None));
        self.verify_ci(&review.workflow, &branch, number, commit, |status| {
            observe(observation(true, Some((status, OffsetDateTime::now_utc()))));
        })
        .await?;
        let pull = self.read_review_pull(number, &branch).await?;
        require_published_commit(&pull, commit)?;
        if pull["draft"] == true {
            self.mark_ready(&pull, number, &branch, commit).await?;
        } else if pull["draft"] != false {
            return Err("ready_pr: invalid draft state".into());
        }
        self.remove_label(ticket, issue, &review.label).await?;
        observe(observation(false, None));
        Ok(pull_url)
    }

    async fn read_review_pull(&self, number: u64, branch: &str) -> Result<Value, String> {
        let pull = self
            .api
            .request(Method::GET, self.url(&["pulls", &number.to_string()]), None)
            .await
            .map_err(|error| format!("read_pr: {error}"))?;
        if self.scoped_pull_number(&pull, branch) != Some(number) {
            return Err("read_pr: pull request is outside the configured destination".into());
        }
        if pull["state"] != "open" {
            return Err(format!(
                "read_pr: {} is closed or merged",
                self.pull_url(number)
            ));
        }
        Ok(pull)
    }

    async fn verify_ci(
        &self,
        workflow: &str,
        branch: &str,
        number: u64,
        commit: &str,
        observe: impl FnOnce(CiStatus) + Send,
    ) -> Result<(), String> {
        let mut url = self.url(&["actions", "workflows", workflow, "runs"]);
        url.query_pairs_mut().extend_pairs([
            ("event", "pull_request"),
            ("branch", branch),
            ("head_sha", commit),
            ("per_page", "100"),
        ]);
        let data = self
            .api
            .request(Method::GET, url, None)
            .await
            .map_err(|error| format!("ci: {error}"))?;
        let (id, run) = data["workflow_runs"]
            .as_array()
            .ok_or("ci: invalid GitHub response")?
            .iter()
            .filter(|run| {
                run["event"] == "pull_request"
                    && run["head_branch"] == branch
                    && run["head_sha"] == commit
                    && run["pull_requests"]
                        .as_array()
                        .is_some_and(|pulls| pulls.iter().any(|pull| pull["number"] == number))
            })
            .filter_map(|run| Some((run["id"].as_u64()?, run)))
            .max_by_key(|(id, _)| *id)
            .ok_or("ci: no run for this pull request and commit yet")?;
        let run_url = format!("https://github.com/{}/actions/runs/{id}", self.repository);
        observe(match (run["status"].as_str(), run["conclusion"].as_str()) {
            (Some("completed"), Some("success")) => CiStatus::Success,
            (Some("completed"), Some(_)) => CiStatus::Failed,
            (Some("queued" | "requested" | "pending" | "waiting" | "in_progress"), _) => {
                CiStatus::Pending
            }
            _ => CiStatus::Unknown,
        });
        if run["status"] != "completed" {
            return Err(format!("ci: workflow is still running ({run_url})"));
        }
        if run["conclusion"] != "success" {
            let conclusion = run["conclusion"].as_str().unwrap_or("unknown");
            return Err(format!(
                "ci: workflow concluded with {conclusion} ({run_url})"
            ));
        }
        Ok(())
    }

    async fn mark_ready(
        &self,
        pull: &Value,
        number: u64,
        branch: &str,
        commit: &str,
    ) -> Result<(), String> {
        let id = pull["node_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or("ready_pr: missing pull request node identity")?;
        let query = format!(
            r#"
            mutation($id: ID!) {{
                markPullRequestReadyForReview(input: {{pullRequestId: $id}}) {{
                    pullRequest {{ {SCOPE} isDraft headRefOid }}
                }}
            }}
        "#
        );
        let data = self
            .graphql(&query, json!({"id": id}))
            .await
            .map_err(|error| format!("ready_pr: {error}"))?;
        let ready = &data["markPullRequestReadyForReview"]["pullRequest"];
        if !self.matches_graphql_pull(ready, number, branch)
            || ready["isDraft"] != false
            || ready["headRefOid"] != commit
        {
            return Err("ready_pr: unexpected pull request or commit".into());
        }
        Ok(())
    }

    async fn remove_label(&self, ticket: &Ticket, issue: u64, label: &str) -> Result<(), String> {
        let issue = issue.to_string();
        let before = self.issue_labels(ticket, &issue).await?;
        let Some(name) = matching_label(&before, label)? else {
            return Ok(());
        };
        let result = self
            .api
            .request(
                Method::DELETE,
                self.url(&["issues", &issue, "labels", name]),
                None,
            )
            .await;
        if let Ok(labels) = &result
            && matches!(matching_label(labels, label), Ok(None))
        {
            return Ok(());
        }
        let after = self.issue_labels(ticket, &issue).await?;
        if matching_label(&after, label)?.is_some() {
            return Err(format!(
                "remove_label: {}",
                result
                    .err()
                    .as_deref()
                    .unwrap_or("routing label is still present")
            ));
        }
        Ok(())
    }

    async fn issue_labels(&self, ticket: &Ticket, issue: &str) -> Result<Value, String> {
        let data = self
            .api
            .request(Method::GET, self.url(&["issues", issue]), None)
            .await
            .map_err(|error| format!("remove_label: {error}"))?;
        if data["state"] != "open"
            || data["number"]
                .as_u64()
                .map(|number| number.to_string())
                .as_deref()
                != Some(issue)
            || data["id"].as_u64().map(|id| id.to_string()).as_deref() != Some(&ticket.id)
            || !data["pull_request"].is_null()
        {
            return Err("remove_label: expected the open ticket".into());
        }
        Ok(data["labels"].clone())
    }

    async fn graphql(&self, query: &str, variables: Value) -> Result<Value, String> {
        let response = self
            .api
            .request(
                Method::POST,
                Url::parse("https://api.github.com/graphql").expect("fixed GitHub GraphQL URL"),
                Some(json!({"query": query, "variables": variables})),
            )
            .await?;
        if !response["errors"].is_null() || !response["data"].is_object() {
            return Err("invalid or unsuccessful GitHub GraphQL response".into());
        }
        Ok(response["data"].clone())
    }

    fn matches_graphql_pull(&self, pull: &Value, number: u64, branch: &str) -> bool {
        pull["number"] == number
            && pull["state"] == "OPEN"
            && pull["headRefName"] == branch
            && pull["baseRefName"] == self.base
            && ["repository", "headRepository"].into_iter().all(|field| {
                pull[field]["nameWithOwner"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&self.repository))
            })
    }

    pub async fn feedback(
        &self,
        ticket: &Ticket,
        args: &Value,
        observe: impl FnOnce(ReviewObservation) + Send,
    ) -> Result<String, String> {
        if !self.review_enabled() || !args.as_object().is_some_and(|args| args.is_empty()) {
            return Err("request: review feedback expects an empty object".into());
        }
        let branch = format!("{BRANCH_NAMESPACE}/GH-{}", ticket_number(ticket)?);
        self.validate_destination().await?;
        let Some(number) = self.find_pull(&branch).await? else {
            return Ok(json!({"pull_request": null}).to_string());
        };
        let pull = self.read_review_pull(number, &branch).await?;
        let commit = pull["head"]["sha"]
            .as_str()
            .filter(|sha| valid_sha(sha))
            .ok_or("read_pr: missing or invalid pull request head SHA")?;
        let pull_url = self.pull_url(number);
        observe(ReviewObservation {
            pull_url: pull_url.clone(),
            commit: commit.into(),
            awaiting_review: pull["draft"] == true,
            ci: None,
        });
        let mut reviews = self
            .pull_feedback(
                number,
                &branch,
                "reviews",
                &format!("{COMMENT} state submittedAt commit {{ oid }}"),
            )
            .await?;
        reviews.retain(|review| review["state"] != "PENDING");
        let comments = self
            .pull_feedback(number, &branch, "comments", COMMENT)
            .await?;
        let thread_fields = format!("id isResolved isOutdated path diffSide startDiffSide line startLine originalLine originalStartLine
            comments(first: 50) {{ {PAGE_INFO} nodes {{ {COMMENT} }} }}");
        let mut threads = Vec::new();
        for mut thread in self
            .pull_feedback(number, &branch, "reviewThreads", &thread_fields)
            .await?
        {
            match thread["isResolved"].as_bool() {
                Some(true) => continue,
                Some(false) => {}
                None => return Err("feedback: invalid thread resolution state".into()),
            }
            thread["comments"] = json!(self.thread_comments(&thread, number, &branch).await?);
            threads.push(thread);
        }
        Ok(json!({
            "pull_request": pull_url,
            "commit": commit,
            "publication_verified": require_published_commit(&pull, commit).is_ok(),
            "draft": pull["draft"],
            "reviews": reviews,
            "comments": comments,
            "threads": threads,
        })
        .to_string())
    }

    async fn pull_feedback(
        &self,
        number: u64,
        branch: &str,
        connection: &str,
        fields: &str,
    ) -> Result<Vec<Value>, String> {
        let (owner, name) = self
            .repository
            .split_once('/')
            .expect("validated repository");
        let query = format!(
            r#"
            query($owner: String!, $name: String!, $number: Int!, $cursor: String) {{
                repository(owner: $owner, name: $name) {{
                    pullRequest(number: $number) {{
                        {SCOPE}
                        {connection}(first: 50, after: $cursor) {{ {PAGE_INFO} nodes {{ {fields} }} }}
                    }}
                }}
            }}
        "#
        );
        let mut values = Vec::new();
        let mut cursor = None::<String>;
        let mut seen = HashSet::new();
        loop {
            let data = self
                .graphql(
                    &query,
                    json!({
                        "owner": owner, "name": name, "number": number, "cursor": cursor,
                    }),
                )
                .await
                .map_err(|error| format!("feedback: {error}"))?;
            let pull = &data["repository"]["pullRequest"];
            if !self.matches_graphql_pull(pull, number, branch) {
                return Err("feedback: pull request was closed, merged or moved outside the configured destination".into());
            }
            cursor = append_page(&pull[connection], &mut values, &mut seen)?;
            if cursor.is_none() {
                return Ok(values);
            }
        }
    }

    async fn thread_comments(
        &self,
        thread: &Value,
        number: u64,
        branch: &str,
    ) -> Result<Vec<Value>, String> {
        let id = thread["id"]
            .as_str()
            .ok_or("feedback: invalid thread identity")?;
        let query = format!(
            r#"
            query($id: ID!, $cursor: String!) {{
                node(id: $id) {{
                    ... on PullRequestReviewThread {{
                        id isResolved pullRequest {{ {SCOPE} }}
                        comments(first: 50, after: $cursor) {{ {PAGE_INFO} nodes {{ {COMMENT} }} }}
                    }}
                }}
            }}
        "#
        );
        let mut comments = Vec::new();
        let mut seen = HashSet::new();
        let mut cursor = append_page(&thread["comments"], &mut comments, &mut seen)?;
        while let Some(next) = cursor {
            let data = self
                .graphql(&query, json!({"id": id, "cursor": next}))
                .await
                .map_err(|error| format!("feedback: {error}"))?;
            let thread = &data["node"];
            if thread["id"] != id
                || thread["isResolved"] != false
                || !self.matches_graphql_pull(&thread["pullRequest"], number, branch)
            {
                return Err("feedback: review thread changed while reading comments".into());
            }
            cursor = append_page(&thread["comments"], &mut comments, &mut seen)?;
        }
        Ok(comments)
    }
}

fn require_published_commit(pull: &Value, commit: &str) -> Result<(), String> {
    let section_commit = pull["body"]
        .as_str()
        .and_then(|body| body.rsplit_once(REVIEW_START))
        .and_then(|(_, section)| section.split_once(REVIEW_END))
        .and_then(|(section, _)| section.trim_start().lines().nth(2));
    if pull["head"]["sha"] != commit || section_commit != Some(&format!("Commit: `{commit}`")) {
        return Err(
            "read_pr: pull request publication is not verified for the requested commit".into(),
        );
    }
    Ok(())
}

fn append_page(
    page: &Value,
    values: &mut Vec<Value>,
    seen: &mut HashSet<String>,
) -> Result<Option<String>, String> {
    let nodes = page["nodes"]
        .as_array()
        .ok_or("feedback: invalid response page")?;
    values.extend(nodes.iter().cloned());
    match page["pageInfo"]["hasNextPage"].as_bool() {
        Some(false) => Ok(None),
        Some(true) => page["pageInfo"]["endCursor"]
            .as_str()
            .filter(|cursor| !cursor.is_empty() && seen.insert((*cursor).to_owned()))
            .map(|cursor| Some(cursor.to_owned()))
            .ok_or_else(|| "feedback: invalid pagination cursor".into()),
        None => Err("feedback: invalid pagination state".into()),
    }
}

fn matching_label<'a>(labels: &'a Value, label: &str) -> Result<Option<&'a str>, String> {
    let labels = labels
        .as_array()
        .ok_or("remove_label: invalid labels response")?;
    let mut matching = None;
    for entry in labels {
        let name = entry["name"]
            .as_str()
            .ok_or("remove_label: invalid label name")?;
        if normalized(name) == label {
            matching = Some(name);
        }
    }
    Ok(matching)
}
