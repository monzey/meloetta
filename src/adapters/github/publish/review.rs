use super::{
    Publisher, REVIEW_END, REVIEW_START, git_head, ticket_issue_id, ticket_number, valid_sha,
};
use crate::{
    agent::{
        CiObservation, CiStatus, MergeConflict, ReadyReview, ReviewCheck, ReviewObservation,
        ReviewOutcome, ReviewTarget,
    },
    tracker::{Ticket, normalized},
};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path};
use time::OffsetDateTime;

mod ci_logs;

pub const FEEDBACK_TOOL: &str = "github_review_feedback";
pub const HANDOFF_TOOL: &str = "github_handoff";

const SCOPE: &str = "number state baseRefName headRefName headRepository { nameWithOwner } repository { nameWithOwner }";
const PAGE_INFO: &str = "pageInfo { hasNextPage endCursor }";
const COMMENT: &str = "url body bodyHTML createdAt author { login }";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Handoff<'a> {
    commit: &'a str,
}

type ReviewError = (ReviewOutcome, String);

struct CiRun {
    id: u64,
    status: CiStatus,
    conclusion: Option<String>,
}

impl Publisher {
    pub async fn ready_reviews(&self) -> Result<Vec<ReadyReview>, String> {
        if !self.review_enabled() {
            return Ok(Vec::new());
        }
        let mut candidates = Vec::new();
        let mut seen = HashSet::new();
        // GitHub only accepts exact base names. Scan open PRs once for mixed policies.
        let scan_all = self.targets().iter().any(|rule| rule.ends_with('*'));
        for base in self.targets() {
            for page in 1u64.. {
                let mut url = self.url(&["pulls"]);
                url.query_pairs_mut().extend_pairs([
                    ("state", "open"),
                    ("per_page", "100"),
                    ("sort", "created"),
                    ("direction", "asc"),
                    ("page", &page.to_string()),
                ]);
                if !scan_all {
                    url.query_pairs_mut().append_pair("base", base);
                }
                let data = self.api.request(Method::GET, url, None).await?;
                let pulls = data.as_array().ok_or("invalid GitHub pull request page")?;
                for pull in pulls {
                    if let Some(candidate) = self.ready_candidate(pull)
                        && seen.insert(candidate.target.number)
                    {
                        candidates.push(candidate);
                    }
                }
                if pulls.len() < 100 {
                    break;
                }
            }
            if scan_all {
                break;
            }
        }
        Ok(candidates)
    }

    fn ready_candidate(&self, pull: &Value) -> Option<ReadyReview> {
        if pull["draft"] != false {
            return None;
        }
        let branch = pull["head"]["ref"].as_str()?;
        let issue = review_section(pull)?
            .lines()
            .next()?
            .rsplit('/')
            .next()?
            .parse::<u64>()
            .ok()?;
        let scope = self.resume(issue).ok()?;
        let pull_base = pull["base"]["ref"].as_str()?;
        if !scope.allows_target(pull_base) {
            return None;
        }
        let number = scope.pull_number(pull, branch)?;
        let identifier = format!("GH-{issue}");
        if !scope.can_lookup(issue)
            || issue == 0
            || branch != scope.branch(issue)
            || scope
                .binding
                .as_ref()
                .is_some_and(|b| pull["head"]["sha"] != b.commit)
        {
            return None;
        }
        let commit = pull["head"]["sha"].as_str().filter(|sha| valid_sha(sha))?;
        self.require_review_issue(pull, issue).ok()?;
        require_published_commit(pull, commit).ok()?;
        Some(ReadyReview {
            identifier,
            target: ReviewTarget {
                number,
                pull_url: self.pull_url(number),
                commit: commit.into(),
            },
        })
    }

    pub(super) fn require_review_issue(&self, pull: &Value, issue: u64) -> Result<(), String> {
        let expected = self.issue_link(issue);
        if review_section(pull)
            .and_then(|section| section.lines().next())
            .is_some_and(|line| line.eq_ignore_ascii_case(&expected))
        {
            Ok(())
        } else {
            Err("read_pr: publication points to a different issue".into())
        }
    }

    async fn review_reactivation_pull(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> Result<(u64, String, Value), ReviewError> {
        let issue = ticket_number(ticket).map_err(|error| (ReviewOutcome::Blocked, error))?;
        if !self.review_enabled()
            || !target
                .pull_url
                .eq_ignore_ascii_case(&self.pull_url(target.number))
            || !valid_sha(&target.commit)
        {
            return Err((
                ReviewOutcome::Blocked,
                "invalid publication identity".into(),
            ));
        }
        let head = git_head(cwd)
            .await
            .map_err(|error| (ReviewOutcome::Changed, error))?;
        if head.trim() != target.commit {
            return Err((ReviewOutcome::Changed, "workspace HEAD changed".into()));
        }
        let branch = self.branch(issue);
        let pull = self.published_pull(target, &branch, issue).await?;
        if !pull["draft"].is_boolean() {
            return Err((
                ReviewOutcome::Unavailable,
                "read_pr: invalid draft state".into(),
            ));
        }
        Ok((issue, branch, pull))
    }

    pub async fn check_ready_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        reactivating: bool,
    ) -> ReviewOutcome {
        let Ok(scope) = ticket_number(ticket).and_then(|i| self.resume(i)) else {
            return ReviewOutcome::Blocked;
        };
        let pull = match scope.review_reactivation_pull(ticket, cwd, target).await {
            Ok((_, _, pull)) => pull,
            Err((outcome, reason)) => {
                if outcome == ReviewOutcome::Unavailable {
                    tracing::warn!(event = "ready_review_read_failed", issue_id = %ticket.id, %reason);
                }
                return outcome;
            }
        };
        let draft = pull["draft"] == true;
        if draft && !reactivating {
            return ReviewOutcome::Withdrawn;
        }
        match scope.check_mergeability(&pull) {
            Err((outcome, _)) => outcome,
            Ok(()) if draft => ReviewOutcome::Ready,
            Ok(()) => ReviewOutcome::Withdrawn,
        }
    }

    pub async fn reactivate_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        conflict: Option<&MergeConflict>,
    ) -> Result<bool, ReviewOutcome> {
        let scope = ticket_number(ticket)
            .and_then(|i| self.resume(i))
            .map_err(|_| ReviewOutcome::Blocked)?;
        let result = async {
            let (issue, branch, pull) = scope.review_reactivation_pull(ticket, cwd, target).await?;
            let draft = pull["draft"] == true;
            let conflicting = match scope.check_mergeability(&pull) {
                Err((ReviewOutcome::Conflicting(current), _)) if Some(&current) == conflict => true,
                Err((ReviewOutcome::Conflicting(_), reason)) => {
                    return Err((ReviewOutcome::Waiting, reason));
                }
                Ok(()) if draft => false,
                Ok(()) => {
                    return Err((ReviewOutcome::Withdrawn, "merge conflict cleared".into()));
                }
                Err(error) => return Err(error),
            };
            let issue = issue.to_string();
            let review = scope
                .review
                .as_ref()
                .expect("verified review configuration");
            let unavailable = |reason| (ReviewOutcome::Unavailable, reason);
            if let Some(review_label) = review.label.as_deref() {
                let labels = scope
                    .issue_labels(ticket, &issue)
                    .await
                    .map_err(unavailable)?;
                let routed = matching_label(&labels, review_label)
                    .map_err(unavailable)?
                    .is_some();
                // Keep the issue unrouted until this publication is safely back in draft.
                if !draft {
                    scope
                        .set_draft(&pull, target.number, &branch, &target.commit, true)
                        .await
                        .map_err(unavailable)?;
                }
                if !routed {
                    let labels = scope
                        .api
                        .request(
                            Method::POST,
                            scope.tracker_url(&["issues", &issue, "labels"]),
                            Some(json!({"labels": [review_label]})),
                        )
                        .await
                        .map_err(unavailable)?;
                    if matching_label(&labels, review_label)
                        .map_err(unavailable)?
                        .is_none()
                    {
                        return Err(unavailable(
                            "reactivate_review: routing label is absent".into(),
                        ));
                    }
                }
            } else if review.status.is_some() {
                scope
                    .issue_labels(ticket, &issue)
                    .await
                    .map_err(unavailable)?;
                let project_state = scope
                    .read_project_status(ticket)
                    .await
                    .map_err(unavailable)?;
                if !draft {
                    scope
                        .set_draft(&pull, target.number, &branch, &target.commit, true)
                        .await
                        .map_err(unavailable)?;
                }
                let already_active = project_state
                    .current_status
                    .as_deref()
                    .map(normalized)
                    .is_some_and(|status| scope.project_active_states.contains(&status));
                if !already_active && let Some(target_active) = scope.project_active_states.first()
                {
                    scope
                        .apply_project_item_status(&project_state, target_active, true)
                        .await
                        .map_err(unavailable)?;
                }
            }
            Ok(conflicting)
        }
        .await;
        result.map_err(|(outcome, reason)| {
            if outcome == ReviewOutcome::Unavailable {
                tracing::warn!(event = "review_reactivation_deferred", issue_id = %ticket.id, commit = %target.commit, %reason);
            }
            outcome
        })
    }

    pub fn review_tool_specs() -> [Value; 2] {
        [
            json!({
                "type": "function",
                "name": FEEDBACK_TOOL,
                "description": "Read the existing ticket pull request, submitted reviews, comments, unresolved review threads and CI diagnostics with bounded excerpts for failed jobs. Image paths downloaded into the workspace are included when a comment cites one. A null pull_request means first publication.",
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
        track: impl FnOnce(ReviewTarget) + Send,
        mut observe: impl FnMut(ReviewObservation) + Send,
    ) -> Result<String, String> {
        let result = self
            .handoff_in_scope(ticket, cwd, args, track, &mut observe)
            .await;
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
        track: impl FnOnce(ReviewTarget) + Send,
        observe: &mut (impl FnMut(ReviewObservation) + Send),
    ) -> Result<String, String> {
        let scope = self.resume(ticket_number(ticket)?)?;
        if !scope.review_enabled() {
            return Err("request: review is disabled".into());
        }
        let Handoff { commit } =
            Handoff::deserialize(args).map_err(|_| "request: expected the full commit SHA")?;
        if !valid_sha(commit) || git_head(cwd).await?.trim() != commit {
            return Err("workspace: requested commit is not the current HEAD".into());
        }
        let issue = ticket_number(ticket)?;
        if !scope.can_lookup(issue) {
            return Err("request: no registered publication".into());
        }
        let branch = scope.branch(issue);
        scope.validate_destination().await?;
        let number = scope
            .find_pull(&branch, issue)
            .await?
            .ok_or("find_pr: no published pull request")?;
        let target = ReviewTarget {
            number,
            pull_url: scope.pull_url(number),
            commit: commit.into(),
        };
        let pull = scope
            .published_pull(&target, &branch, issue)
            .await
            .map_err(|(_, reason)| reason)?;
        scope.save(issue, Some(number), commit)?;
        observe(target.observation(true, None));
        track(target.clone());
        if scope.review.as_ref().is_some_and(|r| r.automatic.is_some()) {
            return Err(
                "automatic_review_pending: Meloetta will follow CI and request review".into(),
            );
        }
        scope
            .check_mergeability(&pull)
            .map_err(|(_, reason)| reason)?;
        scope
            .advance_review(ticket, issue, &branch, &target, |ci| {
                observe(target.observation(true, Some(ci)));
            })
            .await
            .map_err(|(_, reason)| reason)?;
        observe(target.observation(false, None));
        Ok(target.pull_url)
    }

    pub async fn follow_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> ReviewCheck {
        self.check_publication(ticket, cwd, target, true).await
    }

    pub async fn inspect_review(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
    ) -> ReviewCheck {
        self.check_publication(ticket, cwd, target, false).await
    }

    async fn check_publication(
        &self,
        ticket: &Ticket,
        cwd: &Path,
        target: &ReviewTarget,
        handoff: bool,
    ) -> ReviewCheck {
        let Ok(scope) = ticket_number(ticket).and_then(|i| self.resume(i)) else {
            return ReviewCheck {
                ci: None,
                outcome: ReviewOutcome::Blocked,
            };
        };
        let mut ci = None;
        let result = async {
            let issue = ticket_number(ticket).map_err(|error| (ReviewOutcome::Blocked, error))?;
            if !target
                .pull_url
                .eq_ignore_ascii_case(&scope.pull_url(target.number))
                || !valid_sha(&target.commit)
            {
                return Err((
                    ReviewOutcome::Blocked,
                    "invalid publication identity".into(),
                ));
            }
            let head = git_head(cwd)
                .await
                .map_err(|error| (ReviewOutcome::Changed, error))?;
            if head.trim() != target.commit {
                return Err((ReviewOutcome::Changed, "workspace HEAD changed".into()));
            }
            let branch = scope.branch(issue);
            let pull = scope.published_pull(target, &branch, issue).await?;
            scope.check_mergeability(&pull)?;
            if !handoff {
                let review = scope
                    .review
                    .as_ref()
                    .ok_or((ReviewOutcome::Blocked, "review disabled".into()))?;
                scope
                    .verify_ci(
                        &review.workflow,
                        &branch,
                        target.number,
                        &target.commit,
                        |observation| ci = Some(observation),
                    )
                    .await?;
                scope.published_pull(target, &branch, issue).await?;
                return Ok(());
            }
            scope
                .advance_review(ticket, issue, &branch, target, |observation| {
                    ci = Some(observation);
                })
                .await
        }
        .await;
        let outcome = match result {
            Ok(()) => ReviewOutcome::Ready,
            Err((outcome, reason)) => {
                if !matches!(
                    outcome,
                    ReviewOutcome::Waiting | ReviewOutcome::Conflicting(_)
                ) {
                    tracing::warn!(event = "review_follow_up", issue_id = %ticket.id, commit = %target.commit, ?outcome, %reason);
                }
                outcome
            }
        };
        ReviewCheck { ci, outcome }
    }

    fn check_mergeability(&self, pull: &Value) -> Result<(), ReviewError> {
        let state = pull["mergeable_state"].as_str();
        if pull["mergeable"].is_null() || state == Some("unknown") {
            return Err((
                ReviewOutcome::Waiting,
                "read_pr: GitHub is still computing mergeability".into(),
            ));
        }
        if pull["mergeable"] == false || state == Some("dirty") {
            let base_sha = pull["base"]["sha"]
                .as_str()
                .filter(|sha| valid_sha(sha))
                .ok_or((
                    ReviewOutcome::Unavailable,
                    "read_pr: missing or invalid pull request base SHA".into(),
                ))?;
            return Err((
                ReviewOutcome::Conflicting(MergeConflict {
                    base: self.base.clone(),
                    base_sha: base_sha.into(),
                }),
                format!("read_pr: merge conflict with {} ({base_sha})", self.base),
            ));
        }
        Ok(())
    }

    async fn advance_review(
        &self,
        ticket: &Ticket,
        issue: u64,
        branch: &str,
        target: &ReviewTarget,
        observe: impl FnOnce(CiObservation) + Send,
    ) -> Result<(), ReviewError> {
        let review = self
            .review
            .as_ref()
            .ok_or((ReviewOutcome::Blocked, "request: review is disabled".into()))?;
        let ci = self
            .verify_ci(
                &review.workflow,
                branch,
                target.number,
                &target.commit,
                observe,
            )
            .await;
        if matches!(ci, Err((ReviewOutcome::Failed, _))) {
            self.published_pull(target, branch, issue).await?;
        }
        ci?;
        let issue_number = issue.to_string();
        if let Some(review_label) = review.label.as_deref() {
            let labels = self
                .issue_labels(ticket, &issue_number)
                .await
                .map_err(|error| (ReviewOutcome::Unavailable, error))?;
            let label = matching_label(&labels, review_label)
                .map_err(|error| (ReviewOutcome::Unavailable, error))?;
            let pull = self.published_pull(target, branch, issue).await?;
            if pull["draft"] == true {
                if label.is_none() {
                    return Err((
                        ReviewOutcome::Withdrawn,
                        "ready_pr: routing label is absent".into(),
                    ));
                }
                self.set_draft(&pull, target.number, branch, &target.commit, false)
                    .await
                    .map_err(|error| (ReviewOutcome::Unavailable, error))?;
            } else if pull["draft"] != false {
                return Err((
                    ReviewOutcome::Unavailable,
                    "ready_pr: invalid draft state".into(),
                ));
            }
            if let Some(label) = label {
                self.remove_label(ticket, &issue_number, label)
                    .await
                    .map_err(|error| (ReviewOutcome::Unavailable, error))?;
            }
            return Ok(());
        }
        let target_status = review.status.as_deref().ok_or_else(|| {
            (
                ReviewOutcome::Unavailable,
                "ready_pr: missing review status".into(),
            )
        })?;
        self.issue_labels(ticket, &issue_number)
            .await
            .map_err(|error| (ReviewOutcome::Unavailable, error))?;
        let project_state = self.read_project_status(ticket).await.map_err(|error| {
            (
                ReviewOutcome::Unavailable,
                format!("update_status: {error}"),
            )
        })?;
        let current_norm = project_state.current_status.as_deref().map(normalized);
        let target_norm = normalized(target_status);
        if current_norm
            .as_ref()
            .is_some_and(|status| self.project_terminal_states.contains(status))
        {
            return Err((
                ReviewOutcome::Withdrawn,
                "ready_pr: project item is in a terminal state".into(),
            ));
        }
        let pull = self.published_pull(target, branch, issue).await?;
        if pull["draft"] == true {
            let in_active_or_target = self.project_active_states.is_empty()
                || current_norm.as_ref().is_some_and(|status| {
                    *status == target_norm || self.project_active_states.contains(status)
                });
            if !in_active_or_target {
                return Err((
                    ReviewOutcome::Withdrawn,
                    "ready_pr: project item is no longer active".into(),
                ));
            }
            self.set_draft(&pull, target.number, branch, &target.commit, false)
                .await
                .map_err(|error| (ReviewOutcome::Unavailable, error))?;
        } else if pull["draft"] != false {
            return Err((
                ReviewOutcome::Unavailable,
                "ready_pr: invalid draft state".into(),
            ));
        }
        self.apply_project_item_status(&project_state, target_status, true)
            .await
            .map_err(|error| {
                (
                    ReviewOutcome::Unavailable,
                    format!("update_status: {error}"),
                )
            })?;
        Ok(())
    }

    async fn published_pull(
        &self,
        target: &ReviewTarget,
        branch: &str,
        issue: u64,
    ) -> Result<Value, ReviewError> {
        if self
            .binding
            .as_ref()
            .is_some_and(|b| b.commit != target.commit)
        {
            return Err((ReviewOutcome::Changed, "registered SHA changed".into()));
        }
        if !self.can_lookup(issue) {
            return Err((
                ReviewOutcome::Blocked,
                "publication outside workflow scope".into(),
            ));
        }
        let pull = self.read_review_pull(target.number, branch, issue).await?;
        require_published_commit(&pull, &target.commit)
            .map_err(|error| (ReviewOutcome::Changed, error))?;
        Ok(pull)
    }

    async fn read_review_pull(
        &self,
        number: u64,
        branch: &str,
        issue: u64,
    ) -> Result<Value, ReviewError> {
        let pull = self
            .api
            .request(Method::GET, self.url(&["pulls", &number.to_string()]), None)
            .await
            .map_err(|error| (ReviewOutcome::Unavailable, format!("read_pr: {error}")))?;
        if pull["number"].as_u64().is_none() || pull["state"].as_str().is_none() {
            return Err((
                ReviewOutcome::Unavailable,
                "read_pr: invalid GitHub response".into(),
            ));
        }
        if self.scoped_pull_number(&pull, branch) != Some(number) {
            return Err((
                ReviewOutcome::Blocked,
                "read_pr: pull request is outside the configured destination".into(),
            ));
        }
        if pull["state"] != "open" {
            return Err((
                ReviewOutcome::Blocked,
                format!("read_pr: {} is closed or merged", self.pull_url(number)),
            ));
        }
        self.check_existing_issue(&pull, issue)
            .map_err(|error| (ReviewOutcome::Changed, error))?;
        Ok(pull)
    }

    async fn latest_ci_run(
        &self,
        workflow: &str,
        branch: &str,
        number: u64,
        commit: &str,
    ) -> Result<Option<CiRun>, ReviewError> {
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
            .map_err(|error| (ReviewOutcome::Unavailable, format!("ci: {error}")))?;
        let run = data["workflow_runs"]
            .as_array()
            .ok_or((
                ReviewOutcome::Unavailable,
                "ci: invalid GitHub response".into(),
            ))?
            .iter()
            .filter(|run| {
                run["event"] == "pull_request"
                    && run["head_branch"] == branch
                    && run["head_sha"] == commit
                    && self.matches_head_repository(&run["head_repository"])
                    && run["pull_requests"]
                        .as_array()
                        .is_some_and(|pulls| pulls.iter().any(|pull| pull["number"] == number))
            })
            .filter_map(|run| Some((run["id"].as_u64().filter(|id| *id > 0)?, run)))
            .max_by_key(|(id, _)| *id);
        Ok(run.map(|(id, run)| {
            let conclusion = run["conclusion"].as_str();
            let status = match (run["status"].as_str(), conclusion) {
                (Some("completed"), Some("success")) => CiStatus::Success,
                (Some("completed"), Some(_)) => CiStatus::Failed,
                (Some("queued" | "requested" | "pending" | "waiting" | "in_progress"), _) => {
                    CiStatus::Pending
                }
                _ => CiStatus::Unknown,
            };
            CiRun {
                id,
                status,
                conclusion: conclusion.map(str::to_owned),
            }
        }))
    }

    fn ci_run_url(&self, id: u64) -> String {
        format!("https://github.com/{}/actions/runs/{id}", self.repository)
    }

    async fn verify_ci(
        &self,
        workflow: &str,
        branch: &str,
        number: u64,
        commit: &str,
        observe: impl FnOnce(CiObservation) + Send,
    ) -> Result<(), ReviewError> {
        let run = self.latest_ci_run(workflow, branch, number, commit).await?;
        let observed_at = OffsetDateTime::now_utc();
        let Some(CiRun {
            id,
            status,
            conclusion,
        }) = run
        else {
            observe(CiObservation {
                status: CiStatus::Pending,
                observed_at,
                run_url: None,
            });
            let mut message = "ci: no run for this pull request and commit yet".to_owned();
            if let Some(limit) = self.fork_ci_limit() {
                message.push(' ');
                message.push_str(limit);
            }
            return Err((ReviewOutcome::Waiting, message));
        };
        let run_url = self.ci_run_url(id);
        let result = match status {
            CiStatus::Success => Ok(()),
            CiStatus::Failed => {
                let conclusion = conclusion.expect("classified conclusion");
                Err((
                    ReviewOutcome::Failed,
                    format!("ci: workflow concluded with {conclusion} ({run_url})"),
                ))
            }
            CiStatus::Pending => Err((
                ReviewOutcome::Waiting,
                format!("ci: workflow is still running ({run_url})"),
            )),
            CiStatus::Unknown => Err((
                ReviewOutcome::Waiting,
                format!("ci: workflow status is unknown ({run_url})"),
            )),
        };
        observe(CiObservation {
            status,
            observed_at,
            run_url: Some(run_url),
        });
        result
    }

    async fn set_draft(
        &self,
        pull: &Value,
        number: u64,
        branch: &str,
        commit: &str,
        draft: bool,
    ) -> Result<(), String> {
        let (mutation, operation) = if draft {
            ("convertPullRequestToDraft", "draft_pr")
        } else {
            ("markPullRequestReadyForReview", "ready_pr")
        };
        let id = pull["node_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| format!("{operation}: missing pull request node identity"))?;
        let query = format!(
            r#"
            mutation($id: ID!) {{
                {mutation}(input: {{pullRequestId: $id}}) {{
                    pullRequest {{ {SCOPE} isDraft headRefOid }}
                }}
            }}
        "#
        );
        let data = self
            .graphql(&query, json!({"id": id}))
            .await
            .map_err(|error| format!("{operation}: {error}"))?;
        let updated = &data[mutation]["pullRequest"];
        if !self.matches_graphql_pull(updated, number, branch)
            || updated["isDraft"] != draft
            || updated["headRefOid"] != commit
        {
            return Err(format!("{operation}: unexpected pull request or commit"));
        }
        Ok(())
    }

    async fn remove_label(&self, ticket: &Ticket, issue: &str, name: &str) -> Result<(), String> {
        let label = normalized(name);
        let result = self
            .api
            .request(
                Method::DELETE,
                self.tracker_url(&["issues", issue, "labels", name]),
                None,
            )
            .await;
        if let Ok(labels) = &result
            && matches!(matching_label(labels, &label), Ok(None))
        {
            return Ok(());
        }
        let after = self.issue_labels(ticket, issue).await?;
        if matching_label(&after, &label)?.is_some() {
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
            .request(Method::GET, self.tracker_url(&["issues", issue]), None)
            .await
            .map_err(|error| format!("remove_label: {error}"))?;
        let expected_id = ticket_issue_id(ticket);
        if data["state"] != "open"
            || data["number"]
                .as_u64()
                .map(|number| number.to_string())
                .as_deref()
                != Some(issue)
            || data["id"].as_u64().map(|id| id.to_string()).as_deref() != Some(expected_id.as_str())
            || !data["pull_request"].is_null()
        {
            return Err("remove_label: expected the open ticket".into());
        }
        Ok(data["labels"].clone())
    }

    fn matches_graphql_pull(&self, pull: &Value, number: u64, branch: &str) -> bool {
        pull["number"] == number
            && pull["state"] == "OPEN"
            && pull["headRefName"] == branch
            && pull["baseRefName"] == self.base
            && pull["repository"]["nameWithOwner"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(&self.repository))
            && pull["headRepository"]["nameWithOwner"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(self.head_name()))
    }

    pub async fn feedback(
        &self,
        ticket: &Ticket,
        args: &Value,
        observe: impl FnOnce(ReviewObservation) + Send,
    ) -> Result<String, String> {
        self.feedback_in(ticket, args, observe, None).await
    }

    pub async fn feedback_in(
        &self,
        ticket: &Ticket,
        args: &Value,
        observe: impl FnOnce(ReviewObservation) + Send,
        workspace: Option<&Path>,
    ) -> Result<String, String> {
        let scope = self.resume(ticket_number(ticket)?)?;
        if !scope.review_enabled() || !args.as_object().is_some_and(|args| args.is_empty()) {
            return Err("request: review feedback expects an empty object".into());
        }
        let issue = ticket_number(ticket)?;
        if !scope.can_lookup(issue) {
            return Ok(json!({"pull_request":null}).to_string());
        }
        let branch = scope.branch(issue);
        scope.validate_destination().await?;
        let Some(number) = scope.find_pull(&branch, issue).await? else {
            if let Some(binding) = &scope.binding {
                return Ok(
                    json!({"pull_request":null,"source":branch,"target":scope.base,
                    "commit":binding.commit,"publication_verified":false})
                    .to_string(),
                );
            }
            return Ok(json!({"pull_request": null}).to_string());
        };
        let pull = scope
            .read_review_pull(number, &branch, issue)
            .await
            .map_err(|(_, reason)| reason)?;
        let commit = pull["head"]["sha"]
            .as_str()
            .filter(|sha| valid_sha(sha))
            .ok_or("read_pr: missing or invalid pull request head SHA")?;
        let verified = require_published_commit(&pull, commit).is_ok()
            && scope.binding.as_ref().is_none_or(|b| b.commit == commit);
        if verified && scope.binding.as_ref().and_then(|b| b.number).is_none() {
            scope.save(issue, Some(number), commit)?;
        }
        let pull_url = scope.pull_url(number);
        observe(ReviewObservation {
            pull_url: pull_url.clone(),
            commit: commit.into(),
            awaiting_review: pull["draft"] == true,
            ci: None,
        });
        let mut reviews = scope
            .pull_feedback(
                number,
                &branch,
                "reviews",
                &format!("{COMMENT} state submittedAt commit {{ oid }}"),
            )
            .await?;
        reviews.retain(|review| review["state"] != "PENDING");
        let comments = scope
            .pull_feedback(number, &branch, "comments", COMMENT)
            .await?;
        let thread_fields = format!("id isResolved isOutdated path diffSide startDiffSide line startLine originalLine originalStartLine
            comments(first: 50) {{ {PAGE_INFO} nodes {{ {COMMENT} }} }}");
        let mut threads = Vec::new();
        for mut thread in scope
            .pull_feedback(number, &branch, "reviewThreads", &thread_fields)
            .await?
        {
            match thread["isResolved"].as_bool() {
                Some(true) => continue,
                Some(false) => {}
                None => return Err("feedback: invalid thread resolution state".into()),
            }
            thread["comments"] = json!(scope.thread_comments(&thread, number, &branch).await?);
            threads.push(thread);
        }
        let ci = scope.ci_feedback(&branch, number, commit).await;
        let mut feedback = json!({
            "pull_request": pull_url,
            "commit": commit,
            "publication_verified": verified,
            "source": branch,
            "target": scope.base,
            "number": number,
            "repository": scope.repository,
            "draft": pull["draft"],
            "reviews": reviews,
            "comments": comments,
            "threads": threads,
            "ci": ci,
        });
        if scope.head_name() != scope.repository {
            feedback["head_repository"] = json!(scope.head_name());
        }
        if let Some(workspace) = workspace
            && let Ok(client) = super::super::http_client()
        {
            crate::adapters::github::attachments::enrich_review(
                &mut feedback,
                &scope.repository,
                workspace,
                &client,
                &self.token,
                &|| false,
            )
            .await;
        }
        crate::adapters::github::attachments::strip_body_html(&mut feedback);
        Ok(feedback.to_string())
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

pub(super) fn review_section(pull: &Value) -> Option<&str> {
    pull["body"]
        .as_str()
        .and_then(|body| body.rsplit_once(REVIEW_START))
        .and_then(|(_, section)| section.split_once(REVIEW_END))
        .map(|(section, _)| section.trim_start())
}

pub(super) fn require_published_commit(pull: &Value, commit: &str) -> Result<(), String> {
    let section_commit = review_section(pull).and_then(|section| section.lines().nth(2));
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

pub(super) fn matching_label<'a>(
    labels: &'a Value,
    label: &str,
) -> Result<Option<&'a str>, String> {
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
