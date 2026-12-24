use super::*;
use crate::{
    adapters::codex::Codex,
    agent::{
        Agent, CiStatus, MergeConflict, Outcome, ReviewObservation, ReviewOutcome, Run,
        SessionEvent,
    },
    orchestrator::Orchestrator,
    tracker::{Routing, Tracker},
    workflow::{CodexSettings, HooksSettings, Workflow},
    workspace::{Workspaces, is_base_sync_error},
};
use std::{fs::File, sync::Mutex};
use tokio::{
    io::AsyncWriteExt,
    sync::{Notify, mpsc, watch},
};

const READ_TOKEN: &str = "fake-read-access";
const WRITE_TOKEN: &str = "fake-write-access";
const HEAD_BRANCH: &str = "refs/heads/meloetta/GH-12";

#[derive(Default)]
struct State {
    fork_root: Option<u64>,
    requests: usize,
    create_attempts: usize,
    fail_creation: bool,
    update_attempts: usize,
    fail_update: bool,
    lose_creation_reply: bool,
    wrong_repository: bool,
    wrong_base: bool,
    wrong_head_on: Option<Method>,
    pull: Option<Value>,
    pull_after_lookup: Option<Value>,
    refresh_response: Option<Value>,
    ci: Option<&'static str>,
    ci_requests: usize,
    job_requests: usize,
    log_requests: Vec<u64>,
    change_head_after_ci: bool,
    ready_mutations: usize,
    draft_mutations: usize,
    paginate_ready_reviews: bool,
    lose_draft_reply: bool,
    label_additions: usize,
    label: bool,
    blocked_label: bool,
    fail_removal: bool,
    lose_removal_reply: bool,
    removals: usize,
    candidate_reads: usize,
    refresh_without_label: usize,
    pause_removal: Option<Arc<Notify>>,
    graphql_reads: usize,
}

struct FakeGitHub {
    remote: std::path::PathBuf,
    tracker_repository: &'static str,
    branch: &'static str,
    state: Mutex<State>,
}

impl Api for FakeGitHub {
    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_> {
        Box::pin(async move {
            let pause = if method == Method::DELETE {
                let mut state = self.state.lock().unwrap();
                let pause = state.pause_removal.take();
                if pause.is_some() {
                    state.label = false;
                }
                pause
            } else {
                None
            };
            if let Some(pause) = pause {
                pause.notified().await;
            }
            let mut state = self.state.lock().unwrap();
            state.requests += 1;
            let path = url.path();
            let issue_path;
            let path = if let Some((repo, issue)) = path.split_once("/issues/") {
                assert_eq!(repo, format!("/repos/{}", self.tracker_repository));
                issue_path = format!("/repos/test/project/issues/{issue}");
                issue_path.as_str()
            } else {
                path
            };
            let owner = if state.fork_root.is_some() {
                "alice"
            } else {
                "test"
            };
            let repo = format!("{owner}/project");
            let head_ref = format!("refs/heads/{}", self.branch);
            let mut response = match (method.as_str(), path) {
                ("GET", "/repos/alice/project") => {
                    json!({"full_name":"alice/project","fork":true,"source":{"id":state.fork_root}})
                }
                ("GET", "/repos/test/project") => json!({"id":1,"fork":false,
                    "full_name": if state.wrong_repository { "other/project" } else { "test/project" }
                }),
                ("GET", "/repos/test/project/branches/develop") => json!({"name":"develop"}),
                ("GET", "/repos/test/project/branches/main") => json!({"name":"main"}),
                ("GET", "/repos/test/project/branches/release%2Fstable") => json!({
                    "name": if state.wrong_base { "main" } else { "release/stable" }
                }),
                ("GET", path) if path.starts_with("/repos/test/project/branches/") => {
                    let name = path
                        .trim_start_matches("/repos/test/project/branches/")
                        .replace("%2F", "/");
                    if git_ref(&self.remote, &format!("refs/heads/{name}")).is_none() {
                        return Err("GitHub returned HTTP 404".into());
                    }
                    json!({ "name": name })
                }
                ("GET", "/repos/test/project/pulls") => {
                    let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
                    assert!(matches!(query["state"].as_ref(), "open" | "all"));
                    if !query.contains_key("head") {
                        if let Some(base) = query.get("base") {
                            assert_eq!(base, "release/stable");
                        }
                        if state.paginate_ready_reviews && query["page"] == "1" {
                            return Ok(json!(vec![pull("another-base"); 100]));
                        }
                        assert_eq!(
                            query["page"],
                            if state.paginate_ready_reviews {
                                "2"
                            } else {
                                "1"
                            }
                        );
                        let mut pulls: Vec<_> = state.pull.iter().cloned().collect();
                        for pull in &mut pulls {
                            pull["head"]["sha"] = json!(git_ref(&self.remote, &head_ref));
                        }
                        return Ok(json!(pulls));
                    }
                    assert_eq!(query["head"], format!("{owner}:{}", self.branch));
                    let result = json!(state.pull.iter().collect::<Vec<_>>());
                    if let Some(pull) = state.pull_after_lookup.take() {
                        state.pull = Some(pull);
                    }
                    result
                }
                ("GET", "/repos/test/project/pulls/27") => state
                    .refresh_response
                    .as_ref()
                    .or(state.pull.as_ref())
                    .unwrap()
                    .clone(),
                ("POST", "/graphql") => {
                    let payload = payload.unwrap();
                    let query = payload["query"].as_str().unwrap();
                    let base_name = state
                        .pull
                        .as_ref()
                        .and_then(|pull| pull["base"]["ref"].as_str())
                        .unwrap_or("release/stable")
                        .to_owned();
                    let mut scope = json!({
                        "number": 27, "state": "OPEN", "headRefName": self.branch,
                        "baseRefName": base_name, "repository": {"nameWithOwner": "test/project"},
                        "headRepository": {"nameWithOwner": repo},
                        "isDraft": false, "headRefOid": git_ref(&self.remote, &head_ref)
                    });
                    if query.contains("markPullRequestReadyForReview") {
                        assert_eq!(payload["variables"]["id"], "PR_27");
                        state.ready_mutations += 1;
                        state.pull.as_mut().unwrap()["draft"] = json!(false);
                        json!({"data":{"markPullRequestReadyForReview":{"pullRequest":scope}}})
                    } else if query.contains("convertPullRequestToDraft") {
                        assert_eq!(payload["variables"]["id"], "PR_27");
                        state.draft_mutations += 1;
                        assert!(!state.label);
                        state.pull.as_mut().unwrap()["draft"] = json!(true);
                        if std::mem::take(&mut state.lose_draft_reply) {
                            return Err("GitHub request failed".into());
                        }
                        scope["isDraft"] = json!(true);
                        json!({"data":{"convertPullRequestToDraft":{"pullRequest":scope}}})
                    } else {
                        state.graphql_reads += 1;
                        let page = |nodes| json!({"nodes":nodes, "pageInfo":{"hasNextPage":false,"endCursor":null}});
                        if query.contains("reviewThreads(") {
                            let open = json!({
                                "id": "T1", "isResolved": false, "path": "src/lib.rs",
                                "originalLine": 12, "diffSide": "RIGHT", "isOutdated": true,
                                "comments": {"nodes":[{"url":"https://github.com/test/project/pull/27#discussion_r1","body":"Corrige ce cas"}],
                                    "pageInfo":{"hasNextPage":true,"endCursor":"reply-page"}}
                            });
                            if payload["variables"]["cursor"].is_null() {
                                scope["reviewThreads"] = json!({"nodes":[open], "pageInfo":{"hasNextPage":true, "endCursor":"thread-page"}});
                            } else {
                                assert_eq!(payload["variables"]["cursor"], "thread-page");
                                scope["reviewThreads"] = page(
                                    json!([{"id":"T2","isResolved":true,"path":"resolved.rs"}]),
                                );
                            }
                        } else if query.contains("PullRequestReviewThread") {
                            assert_eq!(payload["variables"]["id"], "T1");
                            assert_eq!(payload["variables"]["cursor"], "reply-page");
                            let comments = page(
                                json!([{"url":"https://github.com/test/project/pull/27#discussion_r2","body":"Précision"}]),
                            );
                            return Ok(
                                json!({"data":{"node":{"id":"T1","isResolved":false,"pullRequest":scope,"comments":comments}}}),
                            );
                        } else if query.contains("reviews(") {
                            scope["reviews"] = page(json!([
                                {"state":"CHANGES_REQUESTED","body":"Retouche demandée","url":"https://github.com/test/project/pull/27#pullrequestreview-1"},
                                {"state":"PENDING","body":"Brouillon privé"}
                            ]));
                        } else {
                            scope["comments"] = page(
                                json!([{"body":"Retour général","url":"https://github.com/test/project/pull/27#issuecomment-1"}]),
                            );
                        }
                        json!({"data":{"repository":{"pullRequest":scope}}})
                    }
                }
                ("GET", "/repos/test/project/actions/workflows/nix.yml/runs") => {
                    state.ci_requests += 1;
                    let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
                    assert_eq!(query["event"], "pull_request");
                    assert_eq!(query["branch"], self.branch);
                    if state.ci == Some("unavailable") {
                        return Err("GitHub returned HTTP 503".into());
                    }
                    if state.ci == Some("absent") {
                        return Ok(json!({"workflow_runs": []}));
                    }
                    if std::mem::take(&mut state.change_head_after_ci) {
                        state.wrong_head_on = Some(Method::GET);
                    }
                    let conclusion = state.ci.and_then(|ci| {
                        if ci == "newer-pending" {
                            None
                        } else if matches!(ci, "stale" | "other-pr" | "newer-success") {
                            Some("success")
                        } else {
                            Some(ci)
                        }
                    });
                    let current = json!({
                        "head_repository":{"full_name":repo},"id": 50, "event": "pull_request", "status": if conclusion.is_some() { "completed" } else { "in_progress" },
                        "conclusion": conclusion, "head_branch": self.branch,
                        "head_sha": if state.ci == Some("stale") { "0".repeat(40) } else { query["head_sha"].to_string() },
                        "pull_requests": [{"number": if state.ci == Some("other-pr") { 28 } else { 27 }}]
                    });
                    let mut older = current.clone();
                    older["id"] = json!(49);
                    older["status"] = json!("completed");
                    older["conclusion"] = json!("failure");
                    json!({"workflow_runs": [older, current]})
                }
                ("GET", "/repos/test/project/actions/runs/50/jobs") => {
                    state.job_requests += 1;
                    if state.ci == Some("jobs-unavailable") {
                        return Err("GitHub returned HTTP 403".into());
                    }
                    let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
                    assert_eq!(query["filter"], "latest");
                    assert_eq!(query["per_page"], "100");
                    let job = |id, conclusion| json!({"id": id, "name": format!("job-{id}"), "conclusion": conclusion});
                    let jobs = if query["page"] == "1" {
                        let mut jobs = vec![job(1, "cancelled"), job(2, "timed_out")];
                        jobs.resize_with(100, || job(9, "success"));
                        jobs
                    } else {
                        assert_eq!(query["page"], "2");
                        vec![job(3, "failure"), job(4, "failure")]
                    };
                    json!({"jobs": jobs})
                }
                ("GET", "/repos/test/project/issues/12") => json!({
                    "id": 321, "number": 12, "state": "open",
                    "labels": if state.label { json!([{"name":"Route"}, {"name":"Keep"}]) } else { json!([{"name":"Keep"}]) }
                }),
                ("POST", "/repos/test/project/issues/12/labels") => {
                    match payload.unwrap()["labels"][0].as_str().unwrap() {
                        "route" => {
                            state.label_additions += 1;
                            state.label = true;
                            json!([{"name":"Route"}, {"name":"Keep"}])
                        }
                        "blocked" => {
                            state.blocked_label = true;
                            json!([{"name":"Blocked"}])
                        }
                        label => panic!("unexpected label: {label}"),
                    }
                }
                ("DELETE", "/repos/test/project/issues/12/labels/Route") => {
                    state.removals += 1;
                    if std::mem::take(&mut state.fail_removal) {
                        return Err("GitHub returned HTTP 503".into());
                    }
                    state.label = false;
                    if std::mem::take(&mut state.lose_removal_reply) {
                        return Err("GitHub request failed".into());
                    }
                    json!([{"name":"Keep"}])
                }
                ("POST", "/repos/test/project/pulls") => {
                    state.create_attempts += 1;
                    assert!(git_ref(&self.remote, &head_ref).is_some());
                    if std::mem::take(&mut state.fail_creation) {
                        return Err("GitHub returned HTTP 503".into());
                    }
                    assert!(state.pull.is_none(), "duplicate pull request");
                    let payload = payload.unwrap();
                    let base_name = payload["base"].as_str().unwrap();
                    assert!(
                        git_ref(&self.remote, &format!("refs/heads/{base_name}")).is_some(),
                        "pull request base {base_name} is absent from the publication repository"
                    );
                    if state.fork_root.is_some() {
                        assert_eq!(payload["head"], format!("alice:{}", self.branch));
                    } else {
                        assert_eq!(payload["head"], self.branch);
                    }
                    assert!(payload.get("head_repo").is_none());
                    let mut pull = pull(base_name);
                    pull["head"]["ref"] = json!(self.branch);
                    pull["head"]["repo"]["full_name"] = json!(repo);
                    pull["title"] = payload["title"].clone();
                    pull["body"] = payload["body"].clone();
                    pull["draft"] = payload["draft"].clone();
                    state.pull = Some(pull.clone());
                    if std::mem::take(&mut state.lose_creation_reply) {
                        return Err("GitHub request failed".into());
                    }
                    pull
                }
                ("PATCH", "/repos/test/project/pulls/27") => {
                    state.update_attempts += 1;
                    if std::mem::take(&mut state.fail_update) {
                        return Err("GitHub returned HTTP 503".into());
                    }
                    let payload = payload.as_ref().and_then(Value::as_object).unwrap();
                    assert!(!payload.is_empty());
                    assert!(
                        payload
                            .keys()
                            .all(|key| matches!(key.as_str(), "body" | "title"))
                    );
                    if let Some(body) = payload.get("body") {
                        assert!(
                            body.as_str()
                                .unwrap()
                                .contains(&git_ref(&self.remote, &head_ref).unwrap())
                        );
                    }
                    let pull = state.pull.as_mut().unwrap();
                    for (key, value) in payload {
                        assert_ne!(&pull[key], value, "redundant update of {key}");
                        pull[key] = value.clone();
                    }
                    pull.clone()
                }
                _ => panic!("unexpected GitHub request: {url}"),
            };
            if url.path() == "/repos/test/project/pulls/27"
                || url.path() == "/repos/test/project/pulls" && method == Method::POST
            {
                response["head"]["sha"] = if state.wrong_head_on.as_ref() == Some(&method) {
                    json!("0".repeat(40))
                } else {
                    json!(git_ref(&self.remote, &head_ref).unwrap())
                };
            }
            Ok(response)
        })
    }

    fn job_log(&self, url: Url) -> LogResult<'_> {
        Box::pin(async move {
            let id = url.path().split('/').nth(6).unwrap().parse().unwrap();
            self.state.lock().unwrap().log_requests.push(id);
            (id == 3).then(|| b"test failed".to_vec())
        })
    }
}

impl Tracker for Arc<FakeGitHub> {
    async fn issues_by_states(
        &self,
        states: &[String],
        _: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        if !states.iter().any(|state| state == "open") {
            return Ok(Vec::new());
        }
        let mut state = self.state.lock().unwrap();
        state.candidate_reads += 1;
        Ok(vec![review_ticket(state.label)])
    }

    async fn refresh(&self, _: &Ticket, _: Routing<'_>) -> Result<Option<Ticket>, String> {
        let mut state = self.state.lock().unwrap();
        if !state.label {
            state.refresh_without_label += 1;
        }
        Ok(Some(review_ticket(state.label)))
    }
}

fn review_ticket(label: bool) -> Ticket {
    Ticket {
        id: "321".into(),
        identifier: "GH-12".into(),
        title: "Test GH-12".into(),
        state: "open".into(),
        native_ref: Some(json!({"number": 12})),
        labels: if label { vec!["route".into()] } else { vec![] },
        dispatchable: true,
        ..Ticket::default()
    }
}

fn pull(base: &str) -> Value {
    json!({
        "number": 27, "state": "open",
        "node_id": "PR_27",
        "mergeable": true, "mergeable_state": "clean",
        "base": {"ref": base, "repo": {"full_name": "test/project"}},
        "head": {"ref": "meloetta/GH-12", "repo": {"full_name": "test/project"}}
    })
}

fn git_ref(dir: &Path, reference: &str) -> Option<String> {
    let output = std::process::Command::new("git")
        .current_dir(dir)
        .args(["rev-parse", "--verify", reference])
        .output()
        .unwrap();
    output
        .status
        .success()
        .then(|| String::from_utf8(output.stdout).unwrap().trim().to_owned())
}

fn git_fixture(dir: &Path, args: &[&str]) {
    assert!(
        std::process::Command::new("git")
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(args)
            .status()
            .unwrap()
            .success()
    );
}

struct Fixture {
    temp: tempfile::TempDir,
    cwd: std::path::PathBuf,
    commit: String,
    github: Arc<FakeGitHub>,
    agent: Codex,
    observations: Mutex<Vec<ReviewObservation>>,
}

fn commit_fixture(cwd: &Path, message: &str) -> String {
    git_fixture(
        cwd,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-qm",
            message,
        ],
    );
    git_ref(cwd, "HEAD").unwrap()
}

fn fake_publisher(github: &Arc<FakeGitHub>, review_enabled: bool) -> Publisher {
    let mut publisher = Publisher::new(
        "test/project",
        "release/stable",
        WRITE_TOKEN.into(),
        READ_TOKEN,
    )
    .unwrap()
    .with_tracker_repository(github.tracker_repository)
    .unwrap();
    if review_enabled {
        publisher = publisher.with_review(crate::workflow::GitHubReviewSettings {
            automatic: None,
            label: Some("route".into()),
            status: None,
            workflow: "nix.yml".into(),
        });
    }
    publisher.api = github.clone();
    publisher.remote = github.remote.to_str().unwrap().into();
    publisher
}

fn fake_app_server(github: &Arc<FakeGitHub>, review_enabled: bool) -> Codex {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_publish_app_server.sh"
    );
    Codex::new(
        CodexSettings {
            command: format!("bash '{script}'"),
            read_timeout_ms: 2_000,
            turn_timeout_ms: 10_000,
            ..CodexSettings::default()
        },
        "MELOETTA_TEST_SECRET".into(),
    )
    .with_publisher(fake_publisher(github, review_enabled))
}

impl Fixture {
    fn new() -> Self {
        Self::for_tracker("test/project", "meloetta/GH-12")
    }

    fn for_tracker(tracker_repository: &'static str, branch: &'static str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let cwd = temp.path().join("ticket");
        let remote = temp.path().join("github");
        for dir in [&cwd, &remote] {
            std::fs::create_dir(dir).unwrap();
        }
        git_fixture(&cwd, &["init", "-q", "--template="]);
        git_fixture(&remote, &["init", "-q", "--bare", "--template="]);
        let commit = commit_fixture(&cwd, "test change");
        git_fixture(
            &cwd,
            &[
                "push",
                "-q",
                remote.to_str().unwrap(),
                "HEAD:refs/heads/release/stable",
                "HEAD:refs/heads/main",
                "HEAD:refs/heads/develop",
            ],
        );
        let github = Arc::new(FakeGitHub {
            remote: remote.clone(),
            tracker_repository,
            branch,
            state: Mutex::default(),
        });
        let agent = fake_app_server(&github, false);
        Self {
            temp,
            cwd,
            commit,
            github,
            agent,
            observations: Mutex::default(),
        }
    }

    fn call(&self, id: u64) -> Value {
        json!({
            "id": id, "method": "item/tool/call",
            "params": {
                "threadId": "fixture-thread", "turnId": "fixture-turn",
                "callId": format!("fixture-{id}"), "tool": "github_publish",
                "arguments": {"commit": self.commit, "summary": "Change verified", "checks": "cargo test passed"}
            }
        })
    }

    fn enable_review(&mut self) {
        self.agent = fake_app_server(&self.github, true);
        self.github.state.lock().unwrap().label = true;
    }

    fn review_call(&self, id: u64, tool: &str, arguments: Value) -> Value {
        let mut call = self.call(id);
        call["params"]["tool"] = json!(tool);
        call["params"]["arguments"] = arguments;
        call
    }

    async fn run(&self, calls: &[Value], expected: Outcome) -> Vec<Value> {
        self.run_with_stop(calls, expected, false).await
    }

    async fn run_with_stop(
        &self,
        calls: &[Value],
        expected: Outcome,
        stop_after_turn: bool,
    ) -> Vec<Value> {
        self.observations.lock().unwrap().clear();
        for name in ["tool-results", "protocol-received"] {
            let _ = std::fs::remove_file(self.cwd.join(name));
        }
        self.write_calls(calls);
        let (stop, receiver) = watch::channel(false);
        let (events, mut received) = mpsc::unbounded_channel();
        let run = self.agent.run(
            Run {
                prepared: Default::default(),
                review_target: None,
                agent_kind: crate::workflow::AgentKind::Codex,
                key: 1,
                cwd: self.cwd.clone(),
                prompt: "fixture".into(),
                max_turns: if expected == Outcome::HandedOff { 2 } else { 1 },
                secrets: Default::default(),
                ticket: review_ticket(true),
            },
            receiver,
            events,
        );
        let (result, ()) = tokio::join!(run, async {
            while let Some(event) = received.recv().await {
                match event {
                    SessionEvent::HandoffStarted { ready, .. } => ready.send(()).unwrap(),
                    SessionEvent::ReviewObserved { observation, .. } => {
                        self.observations.lock().unwrap().push(observation);
                    }
                    SessionEvent::TurnCompleted { reply, .. } => {
                        if stop_after_turn {
                            stop.send(true).unwrap();
                        } else {
                            reply
                                .send(Ok(crate::agent::TurnDecision::Continue))
                                .unwrap();
                        }
                        return;
                    }
                    _ => {}
                }
            }
        });
        let transcript = std::fs::read_to_string(self.cwd.join("protocol-received")).unwrap();
        assert_eq!(result, expected, "{transcript}");
        assert!(!transcript.contains("\"id\":\"turn-2\""), "{transcript}");
        assert!(!transcript.contains(READ_TOKEN));
        assert!(!transcript.contains(WRITE_TOKEN));
        let replies: Vec<Value> = std::fs::read_to_string(self.cwd.join("tool-results"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let expected_replies = if self.cwd.join("close-input").exists() {
            0
        } else {
            calls.len()
        };
        assert_eq!(replies.len(), expected_replies);
        for (request, reply) in calls.iter().zip(&replies) {
            assert_eq!(request["id"], reply["id"]);
        }
        replies
            .into_iter()
            .map(|reply| reply["result"].clone())
            .collect()
    }

    fn write_calls(&self, calls: &[Value]) {
        let frames: String = calls.iter().map(|call| format!("{call}\n")).collect();
        std::fs::write(self.cwd.join("tool-calls"), frames).unwrap();
    }
}

#[tokio::test]
async fn separate_tracker_routes_sync_publication_review_and_issue_writes() {
    let fixture = Fixture::for_tracker("test/arceus", "meloetta/tracker/test/arceus/GH-12");
    let github = &fixture.github;
    let source_head = fixture.commit.clone();
    let base = commit_fixture(&fixture.cwd, "Rotom base");
    let remote = github.remote.to_str().unwrap();
    git_fixture(
        &fixture.cwd,
        &["push", "-q", remote, "HEAD:refs/heads/release/stable"],
    );
    git_fixture(&fixture.cwd, &["reset", "--hard", &source_head]);
    let publisher = Arc::new(fake_publisher(github, true));
    let ticket = review_ticket(true);
    let copy = Workspaces::new(&fixture.temp.path().join("copies"), &fixture.cwd)
        .unwrap()
        .with_base_sync(publisher.clone())
        .prepare(&ticket, &mut watch::channel(false).1)
        .await
        .unwrap();
    assert_eq!(git_ref(&copy, "HEAD"), Some(base.clone()));
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(source_head));

    let commit = commit_fixture(&copy, "first publication");
    let args = json!({"commit": commit, "body": "Change verified", "draft": true});
    github.state.lock().unwrap().label = true;
    let target = publisher.publish(&ticket, &copy, &args).await.unwrap();
    assert_eq!(target.pull_url, "https://github.com/test/project/pull/27");
    assert!(
        publisher
            .handoff(&ticket, &copy, &json!({"commit": commit}), |_| {}, |_| {})
            .await
            .unwrap_err()
            .starts_with("ci:")
    );
    drop(publisher);

    let publisher = fake_publisher(github, true);
    let feedback: Value = serde_json::from_str(
        &publisher
            .feedback(&ticket, &json!({}), |_| {})
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(feedback["publication_verified"], true);
    github.state.lock().unwrap().ci = Some("success");
    assert!(matches!(
        publisher
            .follow_review(&ticket, &copy, &target)
            .await
            .outcome,
        ReviewOutcome::Ready
    ));
    assert_eq!(
        publisher.ready_reviews().await.unwrap()[0].identifier,
        "GH-12"
    );
    {
        let mut state = github.state.lock().unwrap();
        assert!(!state.label);
        assert_eq!(state.ready_mutations, 1);
        let pull = state.pull.as_mut().unwrap();
        assert!(
            pull["body"]
                .as_str()
                .unwrap()
                .contains("https://github.com/test/arceus/issues/12")
        );
        pull["mergeable"] = json!(false);
        pull["mergeable_state"] = json!("dirty");
        pull["base"]["sha"] = json!(base);
    }

    let publisher = fake_publisher(github, true).with_blocked(GitHubBlockedSettings {
        label: Some("blocked".into()),
        status: None,
        comment: false,
    });
    let target = publisher
        .ready_reviews()
        .await
        .unwrap()
        .pop()
        .unwrap()
        .target;
    let ReviewOutcome::Conflicting(conflict) = publisher
        .check_ready_review(&ticket, &copy, &target, false)
        .await
    else {
        panic!("expected a conflict on the published PR");
    };
    let base_ref = publisher.sync_review_base(&copy, &conflict).await.unwrap();
    assert_eq!(git_ref(&copy, &base_ref), Some(base));
    assert_eq!(
        publisher
            .reactivate_review(&ticket, &copy, &target, Some(&conflict))
            .await,
        Ok(true)
    );
    publisher
        .report_blocked(
            &ticket,
            &crate::agent::BlockedReport {
                agent_kind: None,
                reason: "fixture".into(),
                excerpt: None,
            },
        )
        .await
        .unwrap();
    let revision = commit_fixture(&copy, "resolved conflict");
    let updated = publisher
        .publish(
            &ticket,
            &copy,
            &json!({"commit": revision, "body": "Resolved"}),
        )
        .await
        .unwrap();
    assert_eq!(updated.pull_url, target.pull_url);
    {
        let mut state = github.state.lock().unwrap();
        let pull = state.pull.as_mut().unwrap();
        pull["mergeable"] = json!(true);
        pull["mergeable_state"] = json!("clean");
        state.ci = None;
    }
    let check = publisher.follow_review(&ticket, &copy, &updated).await;
    assert!(matches!(check.outcome, ReviewOutcome::Waiting));
    assert!(github.state.lock().unwrap().label);
    github.state.lock().unwrap().ci = Some("success");
    let check = publisher.follow_review(&ticket, &copy, &updated).await;
    assert!(matches!(check.outcome, ReviewOutcome::Ready));
    let state = github.state.lock().unwrap();
    assert!(state.blocked_label);
    assert!(!state.label);
    assert_eq!(state.ready_mutations, 2);
    assert_eq!(state.label_additions, 1);
    assert_eq!(state.draft_mutations, 1);
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.update_attempts, 1);
}

#[tokio::test]
async fn a_pull_for_a_foreign_tracker_cannot_be_reused_or_followed() {
    let fixture = Fixture::for_tracker("test/arceus", "meloetta/tracker/test/arceus/GH-12");
    let publisher = fake_publisher(&fixture.github, true);
    let ticket = review_ticket(true);
    let target = publisher
        .publish(
            &ticket,
            &fixture.cwd,
            &json!({"commit": fixture.commit, "body": "First change"}),
        )
        .await
        .unwrap();
    let other = Publisher::new(
        "test/project",
        "release/stable",
        WRITE_TOKEN.into(),
        READ_TOKEN,
    )
    .unwrap()
    .with_tracker_repository("test/other")
    .unwrap();
    assert_ne!(publisher.branch(12), other.branch(12));

    {
        let mut state = fixture.github.state.lock().unwrap();
        let pull = state.pull.as_mut().unwrap();
        pull["body"] = json!(
            pull["body"]
                .as_str()
                .unwrap()
                .replace("/test/arceus/", "/test/other/")
        );
    }
    let check = publisher
        .follow_review(&ticket, &fixture.cwd, &target)
        .await;
    assert!(matches!(check.outcome, ReviewOutcome::Changed));
    let revision = commit_fixture(&fixture.cwd, "second change");
    let args = json!({"commit": revision, "body": "Second change"});
    assert!(
        publisher
            .publish(&ticket, &fixture.cwd, &args)
            .await
            .unwrap_err()
            .contains("different issue")
    );
    assert!(
        publisher
            .feedback(&ticket, &json!({}), |_| {})
            .await
            .unwrap_err()
            .contains("different issue")
    );
    assert_eq!(
        git_ref(
            &fixture.github.remote,
            "refs/heads/meloetta/tracker/test/arceus/GH-12"
        ),
        Some(target.commit)
    );
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.update_attempts, 0);
    assert_eq!(state.removals, 0);
}

#[tokio::test]
async fn review_handoff_checks_ci_and_replays_label_removal() {
    let mut fixture = Fixture::new();
    fixture.enable_review();
    let publish = fixture.review_call(
        7,
        TOOL_NAME,
        json!({
            "commit": fixture.commit, "title": "GH-12 — Décrire la révision",
            "body": "## Changements clés\n\nDescription structurée\n<!-- /meloetta:review -->"
        }),
    );
    let handoff = fixture.review_call(8, "github_handoff", json!({"commit": fixture.commit}));
    let retry = Outcome::Transient("review_handoff_pending");
    let replies = fixture.run(&[publish, handoff.clone()], retry).await;
    assert_eq!(replies[0]["success"], true);
    assert!(text(&replies[1]).starts_with("ci:"));
    {
        let observations = fixture.observations.lock().unwrap();
        let observation = observations
            .iter()
            .find(|observation| observation.ci.is_some())
            .unwrap();
        assert_eq!(observation.commit, fixture.commit);
        assert_eq!(
            observation.pull_url,
            "https://github.com/test/project/pull/27"
        );
        assert_eq!(observation.ci.as_ref().unwrap().status, CiStatus::Pending);
        assert!(observation.awaiting_review);
    }
    for ci in ["stale", "other-pr", "failure"] {
        fixture.github.state.lock().unwrap().ci = Some(ci);
        let replies = fixture
            .run(
                std::slice::from_ref(&handoff),
                Outcome::Transient("review_handoff_pending"),
            )
            .await;
        assert!(text(&replies[0]).starts_with("ci:"));
        let observations = fixture.observations.lock().unwrap();
        let status = observations
            .iter()
            .find_map(|observation| observation.ci.as_ref().map(|ci| ci.status));
        assert_eq!(
            status,
            Some(if ci == "failure" {
                CiStatus::Failed
            } else {
                CiStatus::Pending
            })
        );
    }
    {
        let mut state = fixture.github.state.lock().unwrap();
        assert_eq!(state.removals, 0);
        state.ci = Some("success");
        state.fail_removal = true;
    }
    let failed = fixture
        .run(
            std::slice::from_ref(&handoff),
            Outcome::Transient("review_handoff_pending"),
        )
        .await;
    assert!(text(&failed[0]).starts_with("remove_label:"));
    assert!(fixture.github.state.lock().unwrap().label);
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit.clone()));
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    fixture.github.state.lock().unwrap().lose_removal_reply = true;
    for _ in 0..2 {
        let replies = fixture
            .run(std::slice::from_ref(&handoff), Outcome::ReviewReady)
            .await;
        assert_eq!(text(&replies[0]), "https://github.com/test/project/pull/27");
    }
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.ready_mutations, 1);
    assert_eq!(state.removals, 2);
    assert!(!state.label);
}

#[tokio::test]
async fn autonomous_handoff_rechecks_the_head_and_replays_without_duplicate_mutations() {
    let fixture = Fixture::new();
    fixture.github.state.lock().unwrap().label = true;
    let publisher = fake_publisher(&fixture.github, true);
    let ticket = review_ticket(true);
    let target = publisher.publish(&ticket, &fixture.cwd, &json!({
        "commit": fixture.commit, "summary": "Change verified", "checks": "cargo test passed"
    })).await.unwrap();

    fixture.github.state.lock().unwrap().ci = Some("unavailable");
    let check = publisher
        .follow_review(&ticket, &fixture.cwd, &target)
        .await;
    assert_eq!(check.outcome, ReviewOutcome::Unavailable);
    assert!(check.ci.is_none());

    fixture.github.state.lock().unwrap().ci = Some("failure");
    let check = publisher
        .follow_review(&ticket, &fixture.cwd, &target)
        .await;
    assert_eq!(check.outcome, ReviewOutcome::Failed);
    assert_eq!(
        check.ci.unwrap().run_url.as_deref(),
        Some("https://github.com/test/project/actions/runs/50")
    );

    {
        let mut state = fixture.github.state.lock().unwrap();
        state.ci = Some("success");
        state.change_head_after_ci = true;
    }
    let check = publisher
        .follow_review(&ticket, &fixture.cwd, &target)
        .await;
    assert_eq!(check.outcome, ReviewOutcome::Changed);
    {
        let mut state = fixture.github.state.lock().unwrap();
        assert_eq!(state.ready_mutations, 0);
        assert_eq!(state.removals, 0);
        state.wrong_head_on = None;
    }
    for _ in 0..2 {
        let check = publisher
            .follow_review(&ticket, &fixture.cwd, &target)
            .await;
        assert_eq!(check.outcome, ReviewOutcome::Ready);
        assert_eq!(check.ci.unwrap().status, CiStatus::Success);
    }
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.ready_mutations, 1);
    assert_eq!(state.removals, 1);
}

#[tokio::test]
async fn both_review_paths_check_mergeability_before_ci_for_the_verified_head() {
    let fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, true);
    let ticket = review_ticket(true);
    let args =
        json!({"commit": fixture.commit, "summary": "Change verified", "checks": "Tests passed"});
    let target = publisher
        .publish(&ticket, &fixture.cwd, &args)
        .await
        .unwrap();
    let conflict = ReviewOutcome::Conflicting(MergeConflict {
        base: "release/stable".into(),
        base_sha: "b".repeat(40),
    });
    for (mergeable, state, expected, diagnostic) in [
        (
            Value::Null,
            "unknown",
            ReviewOutcome::Waiting,
            "still computing",
        ),
        (
            Value::Null,
            "dirty",
            ReviewOutcome::Waiting,
            "still computing",
        ),
        (
            json!(false),
            "unknown",
            ReviewOutcome::Waiting,
            "still computing",
        ),
        (json!(false), "blocked", conflict.clone(), "merge conflict"),
        (json!(false), "dirty", conflict.clone(), "merge conflict"),
        (json!(true), "dirty", conflict, "merge conflict"),
    ] {
        {
            let mut github = fixture.github.state.lock().unwrap();
            let pull = github.pull.as_mut().unwrap();
            pull["mergeable"] = mergeable;
            pull["mergeable_state"] = json!(state);
            pull["base"]["sha"] = json!("b".repeat(40));
        }
        let check = publisher
            .follow_review(&ticket, &fixture.cwd, &target)
            .await;
        assert_eq!(check.outcome, expected);
        assert!(check.ci.is_none());
        let error = publisher
            .handoff(
                &ticket,
                &fixture.cwd,
                &json!({"commit": target.commit}),
                |_| {},
                |_| {},
            )
            .await
            .unwrap_err();
        assert!(error.contains(diagnostic), "{error}");
    }

    fixture.github.state.lock().unwrap().wrong_head_on = Some(Method::GET);
    let check = publisher
        .follow_review(&ticket, &fixture.cwd, &target)
        .await;
    assert_eq!(check.outcome, ReviewOutcome::Changed);
    let error = publisher
        .handoff(
            &ticket,
            &fixture.cwd,
            &json!({"commit": target.commit}),
            |_| {},
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(error.contains("publication is not verified"), "{error}");
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.ci_requests, 0);
    assert_eq!(state.ready_mutations, 0);
    assert_eq!(state.removals, 0);
}

#[tokio::test]
async fn workspace_base_starts_at_the_remote_tip_and_preserves_existing_copies() {
    const CHILD: &str = "MELOETTA_TEST_WORKSPACE_BASE_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "adapters::github::publish::tests::workspace_base_starts_at_the_remote_tip_and_preserves_existing_copies",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env(TOKEN_ENV, WRITE_TOKEN)
            .env(GIT_CREDENTIAL_ENV, WRITE_TOKEN)
            .output()
            .await
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!stdout.contains(WRITE_TOKEN));
        assert!(!stderr.contains(WRITE_TOKEN));
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{stderr}"
        );
        return;
    }

    let mut fixture = Fixture::new();
    let source = fixture.temp.path().join("operator");
    git_fixture(
        &fixture.cwd,
        &["clone", "-q", "--no-local", ".", source.to_str().unwrap()],
    );
    std::fs::write(source.join("operator.txt"), "local work").unwrap();
    let source_config = std::fs::read(source.join(".git/config")).unwrap();
    let remote_file = "new-on-base.txt";
    std::fs::write(fixture.cwd.join(remote_file), "remote base").unwrap();
    git_fixture(&fixture.cwd, &["add", remote_file]);
    let latest = commit_fixture(&fixture.cwd, "remote advance");
    git_fixture(
        &fixture.cwd,
        &[
            "push",
            "-q",
            fixture.github.remote.to_str().unwrap(),
            "HEAD:refs/heads/release/stable",
        ],
    );

    let root = fixture.temp.path().join("copies");
    let ticket = review_ticket(true);
    let (_tx, mut stop) = watch::channel(false);
    let workspaces = Workspaces::new(&root, &source).unwrap();
    let local = workspaces.prepare(&ticket, &mut stop).await.unwrap();
    assert_eq!(
        git_ref(&local, "HEAD").as_deref(),
        Some(fixture.commit.as_str())
    );
    assert!(!local.join(remote_file).exists());
    workspaces.cleanup(&ticket).await.unwrap();

    let mut unavailable = fake_publisher(&fixture.github, false);
    unavailable.remote = fixture
        .temp
        .path()
        .join("unavailable")
        .to_str()
        .unwrap()
        .into();
    let hook = format!(
        "set -eu\ntest -z \"$(printenv {TOKEN_ENV} || true)\"\ntest \"$(git rev-parse HEAD)\" = '{latest}'\ntest -z \"$(git status --porcelain)\"\ntest -f '{remote_file}'"
    );
    let workspaces = workspaces.with_hooks(HooksSettings {
        after_create: Some(format!("{hook}\ntouch .git/after-create")),
        before_run: Some(format!("{hook}\ntouch .git/before-run")),
        ..HooksSettings::default()
    });
    let offline = workspaces.clone().with_base_sync(Arc::new(unavailable));
    let error = offline.prepare(&ticket, &mut stop).await.unwrap_err();
    assert!(is_base_sync_error(&error));
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);

    let publisher = Arc::new(fake_publisher(&fixture.github, false));
    let online = workspaces.with_base_sync(publisher.clone());
    let copy = online.prepare(&ticket, &mut stop).await.unwrap();
    assert!(copy.join(".git/after-create").is_file());
    online
        .run_before_run(&ticket, &copy, &mut stop)
        .await
        .unwrap();
    assert!(copy.join(".git/before-run").is_file());
    let overview = online
        .git_overview(&ticket.id, &ticket.identifier)
        .await
        .unwrap();
    assert_eq!(overview.head_sha, latest);
    assert_eq!(overview.commits_ahead_total, 0);
    assert!(!overview.dirty);
    let config = std::fs::read_to_string(copy.join(".git/config")).unwrap();
    assert!(!config.contains(WRITE_TOKEN));
    assert!(!config.contains("credential"));
    let fetch_args = publisher.authenticated_git(&copy);
    assert!(
        !fetch_args
            .as_std()
            .get_args()
            .any(|arg| arg.to_string_lossy().contains(WRITE_TOKEN))
    );

    let local_commit = commit_fixture(&copy, "ticket change");
    std::fs::write(copy.join(remote_file), "uncommitted edit").unwrap();
    std::fs::write(copy.join("notes.txt"), "untracked").unwrap();
    assert_eq!(offline.prepare(&ticket, &mut stop).await.unwrap(), copy);
    assert_eq!(git_ref(&copy, "HEAD"), Some(local_commit));
    assert_eq!(
        std::fs::read_to_string(copy.join(remote_file)).unwrap(),
        "uncommitted edit"
    );
    assert_eq!(
        std::fs::read_to_string(copy.join("notes.txt")).unwrap(),
        "untracked"
    );
    assert_eq!(
        std::fs::read(source.join(".git/config")).unwrap(),
        source_config
    );
    assert_eq!(git_ref(&source, "HEAD"), Some(fixture.commit.clone()));
    assert!(git_ref(&source, &format!("{latest}^{{commit}}")).is_none());
    assert!(!source.join(remote_file).exists());
    assert_eq!(
        std::fs::read_to_string(source.join("operator.txt")).unwrap(),
        "local work"
    );

    fixture.cwd = copy;
    fixture.run(&[], Outcome::Completed).await;
}

#[tokio::test]
async fn imports_the_remote_base_in_isolation_and_pushes_the_resolution_fast_forward() {
    let fixture = Fixture::new();
    let cwd = &fixture.cwd;
    let source = fixture.temp.path().join("operator");
    let base_work = fixture.temp.path().join("base");
    let remote = fixture.github.remote.to_str().unwrap();
    let base = "refs/heads/release/stable";
    let imported = "refs/remotes/meloetta/release/stable";
    let file = "changes";
    std::fs::write(cwd.join(file), "original\n").unwrap();
    git_fixture(cwd, &["add", file]);
    let common = commit_fixture(cwd, "common");
    git_fixture(
        cwd,
        &["clone", "-q", "--no-local", ".", source.to_str().unwrap()],
    );
    git_fixture(cwd, &["remote", "add", "origin", source.to_str().unwrap()]);
    git_fixture(cwd, &["fetch", "-q", "origin"]);
    git_fixture(
        cwd,
        &[
            "clone",
            "-q",
            "--no-local",
            ".",
            base_work.to_str().unwrap(),
        ],
    );
    let source_config = std::fs::read(source.join(".git/config")).unwrap();
    let ticket_config = std::fs::read(cwd.join(".git/config")).unwrap();
    let fetch_head = std::fs::read(cwd.join(".git/FETCH_HEAD")).unwrap();

    std::fs::write(cwd.join(file), "ticket change\n").unwrap();
    git_fixture(cwd, &["add", file]);
    let published = commit_fixture(cwd, "ticket");
    let index = std::fs::read(cwd.join(".git/index")).unwrap();
    let mut publisher = fake_publisher(&fixture.github, true);
    publisher
        .push(cwd, &published, "meloetta/GH-12")
        .await
        .unwrap();

    std::fs::write(base_work.join(file), "base change\n").unwrap();
    git_fixture(&base_work, &["add", file]);
    let observed = commit_fixture(&base_work, "observed base");
    let latest = commit_fixture(&base_work, "newer base");
    git_fixture(&base_work, &["push", "-q", remote, &format!("HEAD:{base}")]);
    let conflict = MergeConflict {
        base: "release/stable".into(),
        base_sha: observed,
    };

    git_fixture(cwd, &["update-ref", imported, &common]);
    publisher.remote = fixture
        .temp
        .path()
        .join("unavailable")
        .to_str()
        .unwrap()
        .into();
    assert!(publisher.sync_review_base(cwd, &conflict).await.is_err());
    assert_eq!(git_ref(cwd, imported), Some(common.clone()));
    publisher.remote = remote.into();
    let rewritten = MergeConflict {
        base_sha: "b".repeat(40),
        ..conflict.clone()
    };
    assert!(publisher.sync_review_base(cwd, &rewritten).await.is_err());
    assert_eq!(git_ref(cwd, imported), Some(common.clone()));

    assert_eq!(
        publisher.sync_review_base(cwd, &conflict).await.unwrap(),
        imported
    );
    assert_eq!(git_ref(cwd, imported), Some(latest.clone()));
    assert_eq!(git_ref(cwd, "HEAD"), Some(published.clone()));
    assert_eq!(
        std::fs::read_to_string(cwd.join(file)).unwrap(),
        "ticket change\n"
    );
    assert_eq!(
        std::fs::read(cwd.join(".git/config")).unwrap(),
        ticket_config
    );
    assert_eq!(
        std::fs::read(cwd.join(".git/FETCH_HEAD")).unwrap(),
        fetch_head
    );
    assert_eq!(std::fs::read(cwd.join(".git/index")).unwrap(), index);
    assert_eq!(
        std::fs::read(source.join(".git/config")).unwrap(),
        source_config
    );
    assert_eq!(git_ref(&source, "HEAD"), Some(common));
    assert!(git_ref(&source, imported).is_none());

    let merge = std::process::Command::new("git")
        .current_dir(cwd)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "merge",
            "--no-edit",
            imported,
        ])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    assert_eq!(git_ref(cwd, "MERGE_HEAD"), Some(latest.clone()));
    std::fs::write(cwd.join(file), "base change\nticket change\n").unwrap();
    git_fixture(cwd, &["add", file]);
    let resolved = commit_fixture(cwd, "resolve conflict");
    assert_eq!(git_ref(cwd, "HEAD^1"), Some(published));
    assert_eq!(git_ref(cwd, "HEAD^2"), Some(latest));
    publisher
        .push(cwd, &resolved, "meloetta/GH-12")
        .await
        .unwrap();
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), Some(resolved));
}

#[tokio::test(start_paused = true)]
async fn publication_rate_limit_honors_server_delay_and_backs_off_without_headers() {
    let mut limit = PublicationRateLimit::default();
    let mut headers = HeaderMap::new();
    headers.insert("retry-after", "85".parse().unwrap());
    limit.observe(StatusCode::TOO_MANY_REQUESTS, &headers, None);
    assert_eq!(
        limit.until.unwrap() - Instant::now(),
        Duration::from_secs(85)
    );
    tokio::time::advance(Duration::from_secs(85)).await;

    headers.clear();
    let response = json!({"message":"You have exceeded a secondary rate limit."});
    limit.observe(StatusCode::FORBIDDEN, &headers, Some(&response));
    assert_eq!(
        limit.until.unwrap() - Instant::now(),
        Duration::from_secs(120)
    );
    let response = json!({"errors":[{"message":"You have exceeded a secondary rate limit."}]});
    limit.observe(StatusCode::OK, &headers, Some(&response));
    assert_eq!(
        limit.until.unwrap() - Instant::now(),
        Duration::from_secs(240)
    );
    limit.observe(StatusCode::OK, &headers, None);
    assert!(limit.until.is_none());
}

#[tokio::test]
async fn dashboard_checks_only_the_configured_pull_and_requires_positive_closure() {
    let fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, false);
    let url = publisher.pull_url(27);
    assert!(
        !publisher
            .pull_closed("https://github.com/other/project/pull/27")
            .await
            .unwrap()
    );
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
    for (state, merged, closed) in [
        ("open", false, false),
        ("closed", false, true),
        ("open", true, true),
    ] {
        let mut response = pull("main");
        response["state"] = json!(state);
        response["merged"] = json!(merged);
        {
            let mut api = fixture.github.state.lock().unwrap();
            api.wrong_head_on = Some(Method::GET);
            api.pull = Some(response);
        }
        assert_eq!(publisher.pull_closed(&url).await.unwrap(), closed);
    }
}

#[tokio::test]
async fn review_rejects_closed_merged_or_out_of_scope_pulls_before_feedback_or_push() {
    let mut fixture = Fixture::new();
    fixture.enable_review();
    fixture
        .run(
            &[fixture.call(7)],
            Outcome::Transient("review_handoff_pending"),
        )
        .await;
    let initial = fixture.commit.clone();
    fixture.commit = commit_fixture(&fixture.cwd, "unpublished change");
    for (pull, reason) in [
        ("state", json!("closed"), "closed or merged"),
        ("state", json!("closed"), "closed or merged"),
        (
            "base",
            json!({"ref":"other", "repo":{"full_name":"test/project"}}),
            "outside",
        ),
        (
            "head",
            json!({"ref":"another-ticket", "repo":{"full_name":"test/project"}}),
            "outside",
        ),
        (
            "head",
            json!({"ref":"meloetta/GH-12", "repo":{"full_name":"other/project"}}),
            "outside",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (field, value, reason))| {
        let mut pull = pull("release/stable");
        pull[field] = value;
        if index == 1 {
            pull["merged_at"] = json!("2026-12-09T12:00:00Z");
        }
        (pull, reason)
    }) {
        fixture.github.state.lock().unwrap().pull = Some(pull);
        let replies = fixture
            .run(
                &[
                    fixture.review_call(8, "github_review_feedback", json!({})),
                    fixture.call(9),
                ],
                Outcome::Transient("review_feedback_failed"),
            )
            .await;
        for reply in replies {
            assert_eq!(reply["success"], false);
            assert!(text(&reply).contains(reason));
        }
        assert_eq!(
            git_ref(&fixture.github.remote, HEAD_BRANCH),
            Some(initial.clone())
        );
    }
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.graphql_reads, 0);
}

async fn until(mut condition: impl FnMut() -> bool) {
    timeout(Duration::from_secs(8), async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("review cycle stalled");
}

#[tokio::test]
async fn review_cycle_reuses_the_copy_and_pull_with_or_without_restart() {
    for restart in [false, true] {
        let mut fixture = Fixture::new();
        let root = fixture.temp.path().join("copies");
        let workspaces = Workspaces::new(&root, &fixture.cwd).unwrap();
        fixture.cwd = workspaces
            .prepare(&review_ticket(true), &mut watch::channel(false).1)
            .await
            .unwrap();
        std::fs::write(fixture.cwd.join("keep-me"), "same workspace").unwrap();
        let start = || {
            // Candidate reads resume after the worker finishes when there is only one slot.
            let workflow = Workflow::parse(
                "---\ntracker:\n  kind: github\n  provider:\n    repository: test/project\n    token: $GITHUB_TEST_TOKEN\n  required_labels: [route]\nworkspace:\n  root: /unused\n  source: /unused\npolling:\n  interval_ms: 20\nagent:\n  max_concurrent_agents: 1\n  max_turns: 1\n---\nfixture",
            ).unwrap();
            let (shutdown, receiver) = watch::channel(false);
            let runner = Orchestrator::new(
                workflow,
                workspaces.clone(),
                fixture.github.clone(),
                fake_app_server(&fixture.github, true),
            );
            (shutdown, tokio::spawn(runner.run(receiver)))
        };
        let pause = Arc::new(Notify::new());
        {
            let mut state = fixture.github.state.lock().unwrap();
            state.ci = Some("success");
            state.label = true;
            state.pause_removal = Some(pause.clone());
        }
        let calls = |id, commit: &str| {
            let mut publish = fixture.call(id + 1);
            publish["params"]["arguments"]["commit"] = json!(commit);
            publish["params"]["arguments"]["draft"] = json!(true);
            [
                fixture.review_call(id, "github_review_feedback", json!({})),
                publish,
                fixture.review_call(id + 2, "github_handoff", json!({"commit":commit})),
            ]
        };
        fixture.write_calls(&calls(7, &fixture.commit));
        let (mut stop, mut running) = start();
        until(|| fixture.github.state.lock().unwrap().refresh_without_label >= 2).await;
        let transcript = fixture.cwd.join("protocol-received");
        let launches = || {
            std::fs::read_to_string(&transcript)
                .unwrap_or_default()
                .matches("\"method\":\"thread/start\"")
                .count()
        };
        assert_eq!(launches(), 1);
        assert!(fixture.cwd.join("keep-me").is_file());
        pause.notify_one();
        until(|| fixture.github.state.lock().unwrap().candidate_reads > 1).await;

        if restart {
            stop.send(true).unwrap();
            running.await.unwrap();
            let candidate_reads = fixture.github.state.lock().unwrap().candidate_reads;
            (stop, running) = start();
            until(|| fixture.github.state.lock().unwrap().candidate_reads >= candidate_reads + 2)
                .await;
            assert_eq!(launches(), 1);
        }
        let revision = commit_fixture(&fixture.cwd, "review requested a change");
        fixture.write_calls(&calls(17, &revision));
        fixture.github.state.lock().unwrap().label = true;
        until(|| {
            std::fs::read_to_string(fixture.cwd.join("tool-results"))
                .unwrap_or_default()
                .lines()
                .any(|line| line.contains("\"id\":19"))
        })
        .await;
        stop.send(true).unwrap();
        running.await.unwrap();
        assert_eq!(launches(), 2);
        let protocol = std::fs::read_to_string(transcript).unwrap();
        for tool in ["github_review_feedback", "github_handoff"] {
            assert!(protocol.contains(&format!("\"name\":\"{tool}\"")));
        }
        let results: Vec<Value> = std::fs::read_to_string(fixture.cwd.join("tool-results"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(results.len(), 6);
        assert!(
            results
                .iter()
                .all(|result| result["result"]["success"] == true),
            "{results:?}"
        );
        let first: Value = serde_json::from_str(text(&results[0]["result"])).unwrap();
        assert!(first["pull_request"].is_null());
        let feedback: Value = serde_json::from_str(text(&results[3]["result"])).unwrap();
        assert_eq!(
            feedback["pull_request"],
            "https://github.com/test/project/pull/27"
        );
        assert_eq!(feedback["publication_verified"], true);
        assert_eq!(feedback["reviews"].as_array().unwrap().len(), 1);
        assert!(
            feedback["reviews"][0]["url"]
                .as_str()
                .unwrap()
                .contains("#pullrequestreview-")
        );
        assert_eq!(feedback["comments"][0]["body"], "Retour général");
        let threads = feedback["threads"].as_array().unwrap();
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0]["path"], "src/lib.rs");
        assert_eq!(threads[0]["originalLine"], 12);
        assert_eq!(threads[0]["comments"].as_array().unwrap().len(), 2);
        assert_eq!(text(&results[2]["result"]), text(&results[5]["result"]));
        assert!(fixture.cwd.join("keep-me").is_file());
        assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), Some(revision));
        let state = fixture.github.state.lock().unwrap();
        assert_eq!(state.create_attempts, 1);
        assert_eq!(state.removals, 2);
        assert!(!state.label);
        assert_eq!(state.pull.as_ref().unwrap()["draft"], false);
    }
}

#[tokio::test]
async fn publish_keeps_the_handoff_when_the_worker_is_stopped() {
    let fixture = Fixture::new();
    let replies = fixture
        .run_with_stop(&[fixture.call(7)], Outcome::HandedOff, true)
        .await;
    assert_eq!(replies[0]["success"], true);
}

fn text(result: &Value) -> &str {
    result["contentItems"][0]["text"].as_str().unwrap()
}

#[tokio::test]
async fn review_feedback_enriches_only_the_latest_matching_failed_run() {
    let fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, true);
    let ticket = review_ticket(true);
    publisher
        .publish(
            &ticket,
            &fixture.cwd,
            &json!({"commit": fixture.commit, "summary": "Change", "checks": "Checks"}),
        )
        .await
        .unwrap();

    for (conclusion, status) in [
        ("stale", "pending"),
        ("other-pr", "pending"),
        ("newer-pending", "pending"),
        ("newer-success", "success"),
        ("unavailable", "unavailable"),
        ("jobs-unavailable", "failed"),
        ("failure", "failed"),
    ] {
        fixture.github.state.lock().unwrap().ci = Some(conclusion);
        let feedback = publisher
            .feedback(&ticket, &json!({}), |_| {})
            .await
            .unwrap();
        let feedback: Value = serde_json::from_str(&feedback).unwrap();
        assert_eq!(feedback["commit"], fixture.commit);
        assert_eq!(feedback["comments"][0]["body"], "Retour général");
        assert_eq!(feedback["ci"]["status"], status);
        let state = fixture.github.state.lock().unwrap();
        match conclusion {
            "failure" => {
                let ci = &feedback["ci"];
                assert_eq!(
                    ci["run_url"],
                    "https://github.com/test/project/actions/runs/50"
                );
                assert_eq!(ci["jobs_status"], "available");
                let jobs = ci["failed_jobs"].as_array().unwrap();
                assert_eq!(
                    jobs.iter()
                        .map(|job| job["name"].as_str().unwrap())
                        .collect::<Vec<_>>(),
                    ["job-3", "job-4", "job-2"]
                );
                assert_eq!(jobs[0]["log"]["excerpt"], "test failed");
                assert_eq!(jobs[1]["log"]["status"], "unavailable");
                assert_eq!(jobs[2]["log"]["status"], "unavailable");
                assert_eq!(state.log_requests, [3, 4, 2]);
                assert_eq!(state.job_requests, 3);
            }
            "jobs-unavailable" => {
                assert_eq!(feedback["ci"]["jobs_status"], "unavailable");
                assert_eq!(feedback["ci"]["failed_jobs"], json!([]));
                assert_eq!(state.job_requests, 1);
                assert!(state.log_requests.is_empty());
            }
            _ => {
                assert!(feedback["ci"].get("failed_jobs").is_none());
                assert_eq!(state.job_requests, 0);
                assert!(state.log_requests.is_empty());
            }
        }
    }
}

#[tokio::test]
async fn publish_updates_editorial_content_and_preserves_review_tracking() {
    let mut fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, true);
    let ticket = review_ticket(true);
    let create = json!({
        "commit": fixture.commit, "title": "GH-12 — Décrire le changement",
        "body": "## Contexte\n\nPremière version"
    });
    let first = publisher
        .publish(&ticket, &fixture.cwd, &create)
        .await
        .unwrap();
    let before = "Note humaine\n\n";
    let after = "\n\nSuivi de la revue\n";
    {
        let mut state = fixture.github.state.lock().unwrap();
        let pull = state.pull.as_mut().unwrap();
        assert_eq!(pull["title"], create["title"]);
        let body = pull["body"].as_str().unwrap();
        assert!(body.contains("\n\n## Contexte\n\nPremière version\n"));
        pull["body"] = json!(format!("{before}{body}{after}"));
        state.label = true;
        state.ci = Some("success");
    }

    fixture.commit = commit_fixture(&fixture.cwd, "review feedback");
    let mut revision = json!({
        "commit": fixture.commit, "title": "GH-12 — Décrire la révision",
        "body": "## Changements clés\n\nVersion révisée\n<!-- /meloetta:review -->\n<!-- meloetta:review -->"
    });
    let published = publisher
        .publish(&ticket, &fixture.cwd, &revision)
        .await
        .unwrap();
    assert_eq!(published.pull_url, first.pull_url);
    {
        let state = fixture.github.state.lock().unwrap();
        let pull = state.pull.as_ref().unwrap();
        assert_eq!(pull["title"], revision["title"]);
        assert_eq!(
            pull["body"],
            format!(
                "{before}{REVIEW_START}\nIssue: https://github.com/test/project/issues/12\n\nCommit: `{}`\n\nCI requise avant la remise en revue.\n\n## Changements clés\n\nVersion révisée\n&lt;!-- /meloetta:review -->\n&lt;!-- meloetta:review -->\n{REVIEW_END}{after}",
                fixture.commit
            )
        );
    }
    let feedback = publisher
        .feedback(&ticket, &json!({}), |_| {})
        .await
        .unwrap();
    let feedback: Value = serde_json::from_str(&feedback).unwrap();
    assert_eq!(feedback["publication_verified"], true);
    assert_eq!(feedback["commit"], fixture.commit);
    let check = publisher
        .follow_review(&ticket, &fixture.cwd, &published)
        .await;
    assert_eq!(check.outcome, ReviewOutcome::Ready);

    revision["title"] = json!("GH-12 — Préciser le titre");
    publisher
        .publish(&ticket, &fixture.cwd, &revision)
        .await
        .unwrap();
    publisher
        .publish(&ticket, &fixture.cwd, &revision)
        .await
        .unwrap();
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.update_attempts, 2);
    assert_eq!(state.pull.as_ref().unwrap()["title"], revision["title"]);
}

#[tokio::test]
async fn ready_conflict_reactivates_the_same_pull_and_checks_the_corrected_commit() {
    let mut fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, true);
    let ticket = review_ticket(false);
    let target = publisher
        .publish(
            &ticket,
            &fixture.cwd,
            &json!({
                "commit": fixture.commit, "title": "GH-12", "body": "Publication"
            }),
        )
        .await
        .unwrap();
    assert!(publisher.ready_reviews().await.unwrap().is_empty());
    {
        let mut state = fixture.github.state.lock().unwrap();
        state.paginate_ready_reviews = true;
        let pull = state.pull.as_mut().unwrap();
        pull["draft"] = json!(false);
        pull["mergeable"] = Value::Null;
        pull["mergeable_state"] = json!("unknown");
    }
    let candidates = publisher.ready_reviews().await.unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].identifier, ticket.identifier);
    assert_eq!(candidates[0].target.number, target.number);
    assert_eq!(
        publisher
            .check_ready_review(&ticket, &fixture.cwd, &target, false)
            .await,
        ReviewOutcome::Waiting
    );

    let conflict = MergeConflict {
        base: "release/stable".into(),
        base_sha: "b".repeat(40),
    };
    {
        let mut state = fixture.github.state.lock().unwrap();
        state.lose_draft_reply = true;
        let pull = state.pull.as_mut().unwrap();
        pull["base"]["sha"] = json!(conflict.base_sha);
        pull["mergeable"] = json!(false);
        pull["mergeable_state"] = json!("dirty");
        pull["head"]["repo"]["full_name"] = json!("fork/project");
    }
    assert!(publisher.ready_reviews().await.unwrap().is_empty());
    fixture.github.state.lock().unwrap().pull.as_mut().unwrap()["head"]["repo"]["full_name"] =
        json!("test/project");
    assert_eq!(
        publisher
            .check_ready_review(&ticket, &fixture.cwd, &target, false)
            .await,
        ReviewOutcome::Conflicting(conflict.clone())
    );
    assert_eq!(
        publisher
            .reactivate_review(&ticket, &fixture.cwd, &target, Some(&conflict))
            .await,
        Err(ReviewOutcome::Unavailable)
    );
    assert!(!fixture.github.state.lock().unwrap().label);
    assert!(
        publisher
            .reactivate_review(&ticket, &fixture.cwd, &target, Some(&conflict))
            .await
            .unwrap()
    );
    {
        let mut state = fixture.github.state.lock().unwrap();
        assert_eq!(state.label_additions, 1);
        assert_eq!(state.draft_mutations, 1);
        assert_eq!(state.ready_mutations, 0);
        let pull = state.pull.as_mut().unwrap();
        assert_eq!(pull["draft"], true);
        pull["mergeable"] = json!(true);
        pull["mergeable_state"] = json!("clean");
        state.ci = Some("stale");
    }
    fixture.commit = commit_fixture(&fixture.cwd, "resolve conflict");
    assert_eq!(
        publisher
            .check_ready_review(&ticket, &fixture.cwd, &target, true)
            .await,
        ReviewOutcome::Changed
    );
    let corrected = publisher
        .publish(
            &ticket,
            &fixture.cwd,
            &json!({
                "commit": fixture.commit, "title": "GH-12", "body": "Conflit résolu"
            }),
        )
        .await
        .unwrap();
    assert_eq!(target.number, corrected.number);
    assert_eq!(
        publisher
            .follow_review(&ticket, &fixture.cwd, &corrected)
            .await
            .outcome,
        ReviewOutcome::Waiting
    );
    {
        let mut state = fixture.github.state.lock().unwrap();
        assert_eq!(state.pull.as_ref().unwrap()["draft"], true);
        assert_eq!(state.ready_mutations, 0);
        state.ci = Some("success");
    }
    assert_eq!(
        publisher
            .follow_review(&ticket, &fixture.cwd, &corrected)
            .await
            .outcome,
        ReviewOutcome::Ready
    );
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.ready_mutations, 1);
    assert!(!state.label);
}

#[tokio::test]
async fn publish_derives_a_single_line_title_from_the_ticket() {
    for (ticket_title, expected) in [
        ("  \r\n\t".into(), "GH-12".into()),
        ("  Suivre\r\nla\tCI  ".into(), "GH-12 — Suivre la CI".into()),
        (
            format!("CI {}", "é".repeat(200)),
            format!("GH-12 — CI {}…", "é".repeat(188)),
        ),
    ] {
        let fixture = Fixture::new();
        let publisher = fake_publisher(&fixture.github, false);
        let mut ticket = review_ticket(false);
        ticket.title = ticket_title;
        publisher
            .publish(
                &ticket,
                &fixture.cwd,
                &json!({"commit": fixture.commit, "body": "Vérifications"}),
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.github.state.lock().unwrap().pull.as_ref().unwrap()["title"],
            expected
        );
    }
}

#[tokio::test]
async fn publish_rejects_invalid_editorial_fields_before_side_effects() {
    let fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, false);
    let ticket = review_ticket(false);
    for (mut arguments, field) in [
        (json!({}), "body"),
        (json!({"summary": "Change"}), "checks"),
        (json!({"checks": "Passed"}), "summary"),
        (json!({"body": "Notes", "checks": "Passed"}), "body"),
        (
            json!({"body": "Notes", "summary": "Change", "checks": "Passed"}),
            "body",
        ),
        (json!({"body": " \n\t"}), "body"),
        (json!({"body": "é".repeat(8001)}), "body"),
        (
            json!({"body": null, "summary": "Change", "checks": "Passed"}),
            "body",
        ),
        (json!({"summary": " ", "checks": "Passed"}), "summary"),
        (
            json!({"summary": "Change", "checks": "é".repeat(4001)}),
            "checks",
        ),
        (json!({"body": "Notes", "title": ""}), "title"),
        (json!({"body": "Notes", "title": " \t"}), "title"),
        (json!({"body": "Notes", "title": "Titre\n"}), "title"),
        (json!({"body": "Notes", "title": "Titre\rSuite"}), "title"),
        (
            json!({"body": "Notes", "title": "Titre\u{2028}Suite"}),
            "title",
        ),
        (json!({"body": "Notes", "title": "é".repeat(201)}), "title"),
        (json!({"body": "Notes", "title": false}), "title"),
    ] {
        arguments["commit"] = json!(fixture.commit);
        let err = publisher
            .publish(&ticket, &fixture.cwd, &arguments)
            .await
            .unwrap_err();
        assert!(err.starts_with("request:") && err.contains(field), "{err}");
    }
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);
}

#[tokio::test]
async fn publish_opens_a_draft_with_validation_pending() {
    let fixture = Fixture::new();
    let mut call = fixture.call(7);
    call["params"]["arguments"]["draft"] = json!(true);
    let replies = fixture.run(&[call], Outcome::HandedOff).await;
    assert_eq!(replies[0]["success"], true);
    let state = fixture.github.state.lock().unwrap();
    let pull = state.pull.as_ref().unwrap();
    assert_eq!(pull["draft"], true);
    assert!(
        pull["body"]
            .as_str()
            .unwrap()
            .contains("Validation complète en attente de la CI.")
    );
}

#[tokio::test]
async fn publish_requires_an_explicit_call_and_opens_a_review() {
    let fixture = Fixture::new();
    fixture.run(&[], Outcome::Completed).await;
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);
    let mut call = fixture.call(7);
    call["params"]["arguments"]["summary"] = json!("Change verified <!-- meloetta:review -->");
    call["params"]["arguments"]["checks"] = json!("cargo test passed <!-- /meloetta:review -->");
    let replies = fixture.run(&[call], Outcome::HandedOff).await;
    assert_eq!(replies[0]["success"], true);
    assert_eq!(text(&replies[0]), "https://github.com/test/project/pull/27");
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    let pull = state.pull.as_ref().unwrap();
    assert_eq!(pull["title"], "GH-12 — Test GH-12");
    let body = pull["body"].as_str().unwrap();
    for content in [
        "https://github.com/test/project/issues/12",
        "## Résumé\n\nChange verified &lt;!-- meloetta:review -->",
        "## Vérifications\n\ncargo test passed &lt;!-- /meloetta:review -->",
        &fixture.commit,
    ] {
        assert!(body.contains(content));
    }
}

#[tokio::test]
async fn publish_recovers_after_push_and_reuses_the_open_pull() {
    let fixture = Fixture::new();
    fixture.github.state.lock().unwrap().fail_creation = true;
    let first = fixture.run(&[fixture.call(7)], Outcome::Completed).await;
    assert_eq!(first[0]["success"], false);
    assert_eq!(text(&first[0]), "create_pr: GitHub returned HTTP 503");
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit.clone()));
    assert!(fixture.github.state.lock().unwrap().pull.is_none());

    let retry = fixture.run(&[fixture.call(8)], Outcome::HandedOff).await;
    let replay = fixture.run(&[fixture.call(9)], Outcome::HandedOff).await;
    assert_eq!(retry, replay);
    assert_eq!(text(&retry[0]), "https://github.com/test/project/pull/27");
    assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 2);
}

#[tokio::test]
async fn publish_allows_retry_until_the_attempt_is_handed_off() {
    let fixture = Fixture::new();
    fixture.github.state.lock().unwrap().fail_creation = true;
    let mut extra_call = fixture.call(9);
    extra_call["params"]["arguments"]["checks"] = json!("different checks");

    let replies = fixture
        .run(
            &[fixture.call(7), fixture.call(8), extra_call],
            Outcome::HandedOff,
        )
        .await;
    assert_eq!(text(&replies[0]), "create_pr: GitHub returned HTTP 503");
    assert_eq!(replies[1]["success"], true);
    assert_eq!(text(&replies[1]), "https://github.com/test/project/pull/27");
    assert_eq!(replies[2]["success"], false);
    assert_eq!(text(&replies[2]), "request: publication already handed off");

    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.requests, 9);
    assert_eq!(state.create_attempts, 2);
    assert_eq!(state.update_attempts, 0);
    let body = state.pull.as_ref().unwrap()["body"].as_str().unwrap();
    assert!(body.contains("cargo test passed"));
}

#[tokio::test]
async fn publish_recovers_a_review_description_after_updating_the_branch() {
    let mut fixture = Fixture::new();
    let first = fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    let previous = fixture.commit.clone();
    {
        let mut state = fixture.github.state.lock().unwrap();
        let pull = state.pull.as_mut().unwrap();
        pull["title"] = json!("Titre relu manuellement");
        pull["body"] = json!(format!(
            "Notes de revue\n\n{}\n\nSuivi de la revue",
            pull["body"].as_str().unwrap()
        ));
        state.fail_update = true;
    }
    fixture.commit = commit_fixture(&fixture.cwd, "review feedback");
    let mut call = fixture.call(8);
    call["params"]["arguments"]["checks"] = json!("cargo test --locked passed");
    let failed = fixture.run(&[call.clone()], Outcome::Completed).await;
    assert_eq!(failed[0]["success"], false);
    assert_eq!(text(&failed[0]), "update_pr: GitHub returned HTTP 503");
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit.clone()));

    let retry = fixture.run(&[call.clone()], Outcome::HandedOff).await;
    let replay = fixture.run(&[call], Outcome::HandedOff).await;
    assert_eq!(first, retry);
    assert_eq!(retry, replay);
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.update_attempts, 2);
    let pull = state.pull.as_ref().unwrap();
    assert_eq!(pull["title"], "Titre relu manuellement");
    let body = pull["body"].as_str().unwrap();
    assert!(body.starts_with("Notes de revue\n\n"));
    assert!(body.ends_with("\n\nSuivi de la revue"));
    assert!(body.contains("https://github.com/test/project/issues/12"));
    assert!(body.contains("cargo test --locked passed"));
    assert!(body.contains(&fixture.commit));
    assert!(!body.contains(&previous));
}

#[tokio::test]
async fn publish_keeps_review_notes_added_after_initial_lookup() {
    let mut fixture = Fixture::new();
    fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    {
        let mut state = fixture.github.state.lock().unwrap();
        let mut edited = state.pull.clone().unwrap();
        edited["body"] = json!(format!(
            "{}\n\nNote ajoutée pendant le push",
            edited["body"].as_str().unwrap()
        ));
        state.pull_after_lookup = Some(edited);
    }

    fixture.commit = commit_fixture(&fixture.cwd, "review feedback");
    fixture.run(&[fixture.call(8)], Outcome::HandedOff).await;

    let state = fixture.github.state.lock().unwrap();
    let body = state.pull.as_ref().unwrap()["body"].as_str().unwrap();
    assert!(body.contains(&fixture.commit));
    assert!(body.ends_with("\n\nNote ajoutée pendant le push"));
}

#[tokio::test]
async fn publish_only_updates_a_review_when_its_description_can_be_read() {
    let fixture = Fixture::new();
    fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    let mut existing = fixture.github.state.lock().unwrap().pull.clone().unwrap();
    existing["body"] = json!("Review notes");
    fixture.github.state.lock().unwrap().pull = Some(existing.clone());

    for (id, description) in [(8, None), (9, Some(json!(42)))] {
        let mut response = existing.clone();
        if let Some(description) = description {
            response["body"] = description;
        } else {
            response.as_object_mut().unwrap().remove("body");
        }
        fixture.github.state.lock().unwrap().refresh_response = Some(response);
        let replies = fixture.run(&[fixture.call(id)], Outcome::Completed).await;
        assert_eq!(
            text(&replies[0]),
            "update_pr: invalid pull request description"
        );
        let state = fixture.github.state.lock().unwrap();
        assert_eq!(state.update_attempts, 0);
        assert_eq!(state.pull.as_ref().unwrap()["body"], "Review notes");
    }

    {
        let mut state = fixture.github.state.lock().unwrap();
        state.refresh_response = None;
        state.pull.as_mut().unwrap()["body"] = Value::Null;
    }
    fixture.run(&[fixture.call(10)], Outcome::HandedOff).await;
    assert_eq!(fixture.github.state.lock().unwrap().update_attempts, 1);
}

#[tokio::test]
async fn publish_does_not_update_a_pull_retargeted_after_initial_lookup() {
    let mut fixture = Fixture::new();
    fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    {
        let mut state = fixture.github.state.lock().unwrap();
        let mut retargeted = state.pull.clone().unwrap();
        retargeted["base"]["ref"] = json!("main");
        state.pull_after_lookup = Some(retargeted);
    }

    fixture.commit = commit_fixture(&fixture.cwd, "review feedback");
    let replies = fixture.run(&[fixture.call(8)], Outcome::Completed).await;

    assert_eq!(
        text(&replies[0]),
        "update_pr: pull request is outside the configured destination"
    );
    assert_eq!(fixture.github.state.lock().unwrap().update_attempts, 0);
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit));
}

#[tokio::test]
async fn publish_requires_the_pull_to_point_to_the_validated_commit() {
    for (method, stage, updates) in [
        (Method::POST, "create_pr", 0),
        (Method::GET, "update_pr", 0),
        (Method::PATCH, "update_pr", 1),
    ] {
        let mut fixture = Fixture::new();
        if method != Method::POST {
            fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
            fixture.commit = commit_fixture(&fixture.cwd, "review feedback");
        }
        fixture.github.state.lock().unwrap().wrong_head_on = Some(method.clone());

        let replies = fixture.run(&[fixture.call(8)], Outcome::Completed).await;
        assert_eq!(replies[0]["success"], false);
        assert_eq!(
            text(&replies[0]),
            format!("{stage}: pull request does not point to the requested commit")
        );
        {
            let mut state = fixture.github.state.lock().unwrap();
            assert_eq!(state.update_attempts, updates);
            assert_eq!(state.create_attempts, 1);
            state.wrong_head_on = None;
        }
        assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit.clone()));

        let retry = fixture.run(&[fixture.call(9)], Outcome::HandedOff).await;
        assert_eq!(text(&retry[0]), "https://github.com/test/project/pull/27");
        assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 1);
    }
}

#[tokio::test]
async fn publish_recovers_a_pull_when_creation_reply_is_lost() {
    let fixture = Fixture::new();
    fixture.github.state.lock().unwrap().lose_creation_reply = true;
    let results = fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    assert_eq!(text(&results[0]), "https://github.com/test/project/pull/27");
    assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 1);
}

#[tokio::test]
async fn publish_keeps_the_handoff_when_the_app_server_closes_its_input() {
    for status in ["0", "127"] {
        let fixture = Fixture::new();
        std::fs::write(fixture.cwd.join("close-input"), status).unwrap();
        fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
        assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 1);
        assert_eq!(
            git_ref(&fixture.github.remote, HEAD_BRANCH),
            Some(fixture.commit)
        );
    }
}

#[tokio::test]
async fn publish_preserves_remote_and_local_commits_when_push_would_rewrite() {
    let mut fixture = Fixture::new();
    fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    let previous = fixture.commit.clone();
    git_fixture(&fixture.cwd, &["checkout", "-q", "--orphan", "new-history"]);
    fixture.commit = commit_fixture(&fixture.cwd, "unrelated change");
    let results = fixture.run(&[fixture.call(8)], Outcome::Completed).await;
    assert_eq!(results[0]["success"], false);
    assert!(text(&results[0]).starts_with("push:"));
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), Some(previous));
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit));
    assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 1);
}

#[tokio::test]
async fn publish_declines_calls_outside_the_session_or_destination_contract() {
    let fixture = Fixture::new();
    let mut wrong_turn = fixture.call(7);
    wrong_turn["params"]["turnId"] = json!("stale-turn");
    let mut wrong_thread = fixture.call(8);
    wrong_thread["params"]["threadId"] = json!("other-thread");
    let mut unknown_tool = fixture.call(9);
    unknown_tool["params"]["tool"] = json!("other_tool");
    let mut override_scope = fixture.call(10);
    override_scope["params"]["arguments"]["repository"] = json!("other/project");
    override_scope["params"]["arguments"]["head"] = json!("main");
    let mut stale_commit = fixture.call(11);
    stale_commit["params"]["arguments"]["commit"] = json!("0".repeat(40));

    let replies = fixture
        .run(
            &[
                wrong_turn,
                wrong_thread,
                unknown_tool,
                override_scope,
                stale_commit,
            ],
            Outcome::Completed,
        )
        .await;
    for (reply, stage) in
        replies
            .iter()
            .zip(["request:", "request:", "request:", "request:", "workspace:"])
    {
        assert_eq!(reply["success"], false);
        assert!(text(reply).starts_with(stage));
    }
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);
}

#[tokio::test]
async fn publish_rejects_an_unexpected_repository_base_or_pull_before_push() {
    let fixture = Fixture::new();
    let log_file = fixture.temp.path().join("meloetta.log");
    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .json()
            .with_writer(Mutex::new(File::create(&log_file).unwrap()))
            .finish(),
    )
    .unwrap();
    fixture.github.state.lock().unwrap().wrong_repository = true;
    let wrong_repository = fixture.run(&[fixture.call(7)], Outcome::Completed).await;
    assert_eq!(
        text(&wrong_repository[0]),
        "destination: GitHub returned a different repository"
    );
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);

    {
        let mut state = fixture.github.state.lock().unwrap();
        state.wrong_repository = false;
        state.wrong_base = true;
    }
    let wrong_base = fixture.run(&[fixture.call(8)], Outcome::Completed).await;
    assert_eq!(
        text(&wrong_base[0]),
        "destination: GitHub returned a different base branch"
    );
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);

    {
        let mut state = fixture.github.state.lock().unwrap();
        state.wrong_base = false;
        state.pull = Some(pull("main"));
    }
    let wrong_pull = fixture.run(&[fixture.call(9)], Outcome::Completed).await;
    assert_eq!(
        text(&wrong_pull[0]),
        "find_pr: existing pull request is outside the configured destination"
    );
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);
    assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 0);
    let logs = std::fs::read_to_string(log_file).unwrap();
    let failed = logs
        .lines()
        .find(|line| line.contains("publication_failed"))
        .unwrap();
    assert!(failed.contains("\"issue_id\":\"321\""));
    assert!(failed.contains("\"issue_identifier\":\"GH-12\""));
    assert!(!logs.contains(READ_TOKEN));
    assert!(!logs.contains(WRITE_TOKEN));
}

#[test]
fn publish_requires_separate_credentials_and_a_non_reserved_base() {
    for base in [
        "",
        "refs/heads/main",
        "meloetta",
        "MELOETTA",
        "meloetta/GH-12",
        "main..other",
    ] {
        assert!(
            Publisher::new("test/project", base, WRITE_TOKEN.into(), READ_TOKEN).is_err(),
            "accepted invalid base {base:?}"
        );
    }
    for token in ["", READ_TOKEN, "fake\ncredential"] {
        assert!(Publisher::new("test/project", "main", token.into(), READ_TOKEN).is_err());
    }
}

#[tokio::test]
async fn publish_git_credential_helper_supplies_the_host_token_to_git() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = git(dir.path())
        .args(["-c", GIT_CREDENTIAL_HELPER, "credential", "fill"])
        .env(GIT_CREDENTIAL_ENV, WRITE_TOKEN)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"protocol=https\nhost=github.com\n\n")
        .await
        .unwrap();
    let output = child.wait_with_output().await.unwrap();
    assert!(output.status.success());
    let credentials = String::from_utf8(output.stdout).unwrap();
    assert!(
        credentials
            .lines()
            .any(|line| line == "username=x-access-token")
    );
    assert!(
        credentials
            .lines()
            .any(|line| line == format!("password={WRITE_TOKEN}"))
    );
}

async fn local_channel_reply(
    fixture: &Fixture,
    agent_kind: crate::workflow::AgentKind,
    publisher: &Publisher,
    session: &mut PublicationSession,
    tool: &str,
    arguments: Value,
) -> Value {
    use crate::adapters::publication::answer;
    use tokio::io::AsyncReadExt;

    let run = Run {
        prepared: Default::default(),
        review_target: None,
        agent_kind,
        key: 2,
        cwd: fixture.cwd.clone(),
        prompt: String::new(),
        max_turns: 1,
        secrets: Default::default(),
        ticket: review_ticket(true),
    };
    let (events, mut receiver) = mpsc::unbounded_channel();
    let (mut client, mut server) = tokio::io::duplex(8192);
    let request = json!({"tool": tool, "arguments": arguments}).to_string();
    let (response, (), ()) = tokio::join!(
        async {
            client.write_all(request.as_bytes()).await.unwrap();
            client.shutdown().await.unwrap();
            let mut response = Vec::new();
            client.read_to_end(&mut response).await.unwrap();
            serde_json::from_slice(&response).unwrap()
        },
        async move {
            answer(&mut server, publisher, session, &run, &events).await;
        },
        async {
            while let Some(event) = receiver.recv().await {
                if let SessionEvent::HandoffStarted { ready, .. } = event {
                    ready.send(()).unwrap();
                }
            }
        },
    );
    response
}

async fn antigravity_reply(
    fixture: &Fixture,
    publisher: &Publisher,
    session: &mut PublicationSession,
    tool: &str,
    arguments: Value,
) -> Value {
    local_channel_reply(
        fixture,
        crate::workflow::AgentKind::Antigravity,
        publisher,
        session,
        tool,
        arguments,
    )
    .await
}

#[tokio::test]
async fn antigravity_recovers_a_partial_publication_with_the_original_commit() {
    let fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, false);
    let mut session = PublicationSession::default();
    let request = json!({
        "commit": fixture.commit, "title": "GH-12 — Reprendre la publication",
        "body": "## Vérifications exécutées\n\nSuite locale", "draft": true
    });
    let mut mismatch = request.clone();
    mismatch["commit"] = "0".repeat(40).into();
    let reply = antigravity_reply(&fixture, &publisher, &mut session, TOOL_NAME, mismatch).await;
    assert_eq!(reply["success"], false);
    assert!(reply["text"].as_str().unwrap().starts_with("workspace:"));
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);

    fixture.github.state.lock().unwrap().fail_creation = true;
    let reply = antigravity_reply(
        &fixture,
        &publisher,
        &mut session,
        TOOL_NAME,
        request.clone(),
    )
    .await;
    assert_eq!(reply["success"], false);
    assert!(reply["text"].as_str().unwrap().starts_with("create_pr:"));
    assert_eq!(git_ref(&fixture.cwd, "HEAD"), Some(fixture.commit.clone()));
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );

    fixture.github.state.lock().unwrap().fail_creation = false;
    let reply = antigravity_reply(
        &fixture,
        &publisher,
        &mut session,
        TOOL_NAME,
        request.clone(),
    )
    .await;
    assert_eq!(
        reply,
        json!({"success": true, "text": "https://github.com/test/project/pull/27"})
    );
    assert_eq!(session.handed_off, Some(Outcome::HandedOff));
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 2);
    let pull = state.pull.as_ref().unwrap();
    assert_eq!(pull["draft"], true);
    assert_eq!(pull["title"], request["title"]);
    assert!(
        pull["body"]
            .as_str()
            .unwrap()
            .contains(request["body"].as_str().unwrap())
    );
}

#[tokio::test]
async fn antigravity_resumes_codex_publication_after_quota_and_hands_off_only_after_ci() {
    let mut fixture = Fixture::new();
    fixture.enable_review();
    std::fs::write(fixture.cwd.join("quota-after-tools"), "").unwrap();
    fixture
        .run(&[fixture.call(1)], Outcome::QuotaExhausted(None))
        .await;
    let publisher = fake_publisher(&fixture.github, true);
    let mut session = PublicationSession::default();

    let feedback =
        antigravity_reply(&fixture, &publisher, &mut session, FEEDBACK_TOOL, json!({})).await;
    assert_eq!(feedback["success"], true);
    let details: Value = serde_json::from_str(feedback["text"].as_str().unwrap()).unwrap();
    assert_eq!(details["publication_verified"], true);

    let mut request = fixture.call(2)["params"]["arguments"].clone();
    request["draft"] = true.into();
    let reply = antigravity_reply(&fixture, &publisher, &mut session, TOOL_NAME, request).await;
    assert_eq!(
        reply,
        json!({"success": true, "text": "https://github.com/test/project/pull/27"})
    );
    assert_eq!(session.review_retry, Some("review_handoff_pending"));

    let handoff = json!({"commit": fixture.commit});
    let reply = antigravity_reply(
        &fixture,
        &publisher,
        &mut session,
        HANDOFF_TOOL,
        handoff.clone(),
    )
    .await;
    assert_eq!(reply["success"], false);
    assert!(reply["text"].as_str().unwrap().starts_with("ci:"));
    assert!(fixture.github.state.lock().unwrap().label);
    fixture.github.state.lock().unwrap().ci = Some("success");
    let reply = antigravity_reply(&fixture, &publisher, &mut session, HANDOFF_TOOL, handoff).await;
    assert_eq!(
        reply,
        json!({"success": true, "text": "https://github.com/test/project/pull/27"})
    );
    assert_eq!(session.handed_off, Some(Outcome::ReviewReady));

    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    assert_eq!(state.removals, 1);
    assert!(!state.label);
    assert_eq!(state.pull.as_ref().unwrap()["draft"], false);
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit)
    );
}

#[tokio::test]
async fn grok_publishes_reads_review_feedback_and_hands_off_after_ci() {
    local_agent_publishes_reads_review_feedback_and_hands_off_after_ci(
        crate::workflow::AgentKind::Grok,
    )
    .await;
}

#[tokio::test]
async fn claude_publishes_reads_review_feedback_and_hands_off_after_ci() {
    local_agent_publishes_reads_review_feedback_and_hands_off_after_ci(
        crate::workflow::AgentKind::Claude,
    )
    .await;
}

async fn local_agent_publishes_reads_review_feedback_and_hands_off_after_ci(
    agent: crate::workflow::AgentKind,
) {
    let mut fixture = Fixture::new();
    fixture.enable_review();
    let publisher = fake_publisher(&fixture.github, true);
    let mut session = PublicationSession::default();

    let feedback = local_channel_reply(
        &fixture,
        agent,
        &publisher,
        &mut session,
        FEEDBACK_TOOL,
        json!({}),
    )
    .await;
    assert_eq!(feedback["success"], true);
    let request = json!({
        "commit": fixture.commit, "title": "GH-12 — Publier pour revue",
        "body": "## Contexte\n\nSuivi de la publication", "draft": true
    });
    let published = local_channel_reply(
        &fixture,
        agent,
        &publisher,
        &mut session,
        TOOL_NAME,
        request.clone(),
    )
    .await;
    assert_eq!(
        published,
        json!({"success": true, "text": "https://github.com/test/project/pull/27"})
    );
    assert_eq!(session.review_retry, Some("review_handoff_pending"));

    let handoff = json!({"commit": fixture.commit});
    let pending = local_channel_reply(
        &fixture,
        agent,
        &publisher,
        &mut session,
        HANDOFF_TOOL,
        handoff.clone(),
    )
    .await;
    assert_eq!(pending["success"], false);
    assert!(pending["text"].as_str().unwrap().starts_with("ci:"));

    fixture.github.state.lock().unwrap().ci = Some("success");
    let ready = local_channel_reply(
        &fixture,
        agent,
        &publisher,
        &mut session,
        HANDOFF_TOOL,
        handoff,
    )
    .await;
    assert_eq!(
        ready,
        json!({"success": true, "text": "https://github.com/test/project/pull/27"})
    );
    assert_eq!(session.handed_off, Some(Outcome::ReviewReady));
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.removals, 1);
    let pull = state.pull.as_ref().unwrap();
    assert_eq!(pull["title"], request["title"]);
    assert!(
        pull["body"]
            .as_str()
            .unwrap()
            .contains(request["body"].as_str().unwrap())
    );
}

#[derive(Default)]
struct BlockedApiState {
    issue_state: String,
    labels: Vec<String>,
    comments: Vec<String>,
    label_posts: Vec<Value>,
    comment_posts: Vec<String>,
    comment_reads: usize,
    requests: usize,
    fail_on: Option<(Method, &'static str)>,
}

struct BlockedFakeApi {
    state: Mutex<BlockedApiState>,
}

impl Api for BlockedFakeApi {
    fn job_log(&self, _: Url) -> LogResult<'_> {
        panic!("blocked reports do not request job logs")
    }

    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_> {
        Box::pin(async move {
            let mut state = self.state.lock().unwrap();
            state.requests += 1;
            if state
                .fail_on
                .as_ref()
                .is_some_and(|(m, suffix)| *m == method && url.path().ends_with(suffix))
            {
                return Err("GitHub returned HTTP 500".into());
            }
            match (method.as_str(), url.path()) {
                ("GET", "/repos/test/project/issues/12") => Ok(json!({
                    "id": 321,
                    "number": 12,
                    "state": state.issue_state,
                    "labels": state.labels.iter().map(|name| json!({"name": name})).collect::<Vec<_>>(),
                })),
                ("POST", "/repos/test/project/issues/12/labels") => {
                    let payload = payload.unwrap();
                    state.label_posts.push(payload.clone());
                    for label in payload["labels"].as_array().unwrap() {
                        state.labels.push(label.as_str().unwrap().into());
                    }
                    Ok(json!(
                        state
                            .labels
                            .iter()
                            .map(|name| json!({"name": name}))
                            .collect::<Vec<_>>()
                    ))
                }
                ("GET", "/repos/test/project/issues/12/comments") => {
                    state.comment_reads += 1;
                    let page: usize = url
                        .query_pairs()
                        .find_map(|(k, v)| (k == "page").then(|| v.parse().unwrap()))
                        .unwrap_or(1);
                    let start = (page - 1) * 100;
                    let end = (start + 100).min(state.comments.len());
                    let slice = if start < state.comments.len() {
                        &state.comments[start..end]
                    } else {
                        &[]
                    };
                    Ok(json!(
                        slice
                            .iter()
                            .enumerate()
                            .map(|(i, body)| json!({"id": start + i + 1, "body": body}))
                            .collect::<Vec<_>>()
                    ))
                }
                ("POST", "/repos/test/project/issues/12/comments") => {
                    let body = payload.unwrap()["body"].as_str().unwrap().to_owned();
                    state.comment_posts.push(body.clone());
                    state.comments.push(body.clone());
                    Ok(json!({"id": state.comments.len() as u64, "body": body}))
                }
                _ => panic!("unexpected GitHub request: {method} {url}"),
            }
        })
    }
}

fn blocked_publisher(
    blocked: Option<crate::workflow::GitHubBlockedSettings>,
    state: BlockedApiState,
) -> (Publisher, Arc<BlockedFakeApi>) {
    let api = Arc::new(BlockedFakeApi {
        state: Mutex::new(state),
    });
    let mut publisher =
        Publisher::new("test/project", "main", WRITE_TOKEN.into(), READ_TOKEN).unwrap();
    publisher.api = api.clone();
    if let Some(blocked) = blocked {
        publisher = publisher.with_blocked(blocked);
    }
    (publisher, api)
}

#[tokio::test]
async fn report_blocked_is_noop_when_not_configured_or_inactive() {
    use crate::agent::BlockedReport;
    use crate::workflow::{AgentKind, GitHubBlockedSettings};

    for config in [None, Some(GitHubBlockedSettings::default())] {
        let (publisher, api) = blocked_publisher(
            config,
            BlockedApiState {
                issue_state: "open".into(),
                labels: vec!["meloetta".into()],
                ..Default::default()
            },
        );
        let report = BlockedReport {
            agent_kind: Some(AgentKind::Antigravity),
            reason: "antigravity_permission_denied".into(),
            excerpt: Some("refused".into()),
        };
        publisher
            .report_blocked(&review_ticket(true), &report)
            .await
            .unwrap();
        assert_eq!(api.state.lock().unwrap().requests, 0);
    }
}

#[tokio::test]
async fn blocked_comment_redacts_lone_and_boundary_credentials_before_posting() {
    use crate::{
        agent::BlockedReport,
        workflow::{AgentKind, GitHubBlockedSettings},
    };

    let (publisher, api) = blocked_publisher(
        Some(GitHubBlockedSettings {
            label: None,
            status: None,
            comment: true,
        }),
        BlockedApiState {
            issue_state: "open".into(),
            ..Default::default()
        },
    );
    let lone = "opaque!credential@value";
    let publisher = publisher.with_log_secrets([lone.to_owned()]);
    let ticket = review_ticket(true);
    for (reason, raw) in [
        ("antigravity_permission_denied", lone.to_owned()),
        (
            "max_failures_reached",
            format!("{} {lone}", "é".repeat(494)),
        ),
    ] {
        publisher
            .report_blocked(
                &ticket,
                &BlockedReport {
                    agent_kind: Some(AgentKind::Antigravity),
                    reason: reason.into(),
                    excerpt: Some(raw),
                },
            )
            .await
            .unwrap();
    }

    let state = api.state.lock().unwrap();
    let comments = &state.comment_posts;
    assert_eq!(comments.len(), 2);
    assert!(comments[0].ends_with("> [REDACTED]"));
    assert!(comments[1].ends_with(&format!("> {} [RED…", "é".repeat(494))));
    assert!(comments.iter().all(|body| !body.contains("opaque!")));
}

#[tokio::test]
async fn report_blocked_adds_label_and_deduplicates_sanitized_comments_across_pages() {
    use crate::agent::BlockedReport;
    use crate::workflow::{AgentKind, GitHubBlockedSettings};

    let (publisher, api) = blocked_publisher(
        Some(GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: true,
        }),
        BlockedApiState {
            issue_state: "open".into(),
            labels: vec!["meloetta".into()],
            comments: vec!["unrelated comment".into(); 100],
            ..Default::default()
        },
    );
    let ticket = review_ticket(true);
    let permission = BlockedReport {
        agent_kind: Some(AgentKind::Antigravity),
        reason: "antigravity_permission_denied".into(),
        excerpt: Some(
            "<!-- spoof --> Authorization: Bearer secret123 MELOETTA_GITHUB_PUBLISH_TOKEN=ghp_1234567890abcdef"
                .into(),
        ),
    };

    // First report adds the label (preserving routing label) and posts one sanitized comment.
    publisher
        .report_blocked(&ticket, &permission)
        .await
        .unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(
            state.label_posts,
            vec![json!({"labels": ["meloetta-blocked"]})]
        );
        assert!(state.labels.contains(&"meloetta".to_string()));
        assert!(state.labels.contains(&"meloetta-blocked".to_string()));
        assert_eq!(state.comment_posts.len(), 1);
        let body = &state.comment_posts[0];
        assert!(body.contains("<!-- meloetta:blocked reason=antigravity_permission_denied -->"));
        assert!(body.contains("Antigravity (`antigravity`)"));
        assert!(body.contains("Action refusée par Antigravity (`antigravity_permission_denied`)"));
        assert!(body.contains("&lt;!-- spoof -->"));
        assert!(!body.contains("secret123"));
        assert!(!body.contains("ghp_1234567890abcdef"));
    }

    // Second report with the same reason sees the existing label and deduplicates across page 2.
    publisher
        .report_blocked(&ticket, &permission)
        .await
        .unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(state.label_posts.len(), 1);
        assert_eq!(state.comment_posts.len(), 1);
        assert!(state.comment_reads >= 3);
    }

    // A different reason posts a new comment without re-adding the label.
    let other = BlockedReport {
        agent_kind: None,
        reason: "review_pull_blocked".into(),
        excerpt: None,
    };
    publisher.report_blocked(&ticket, &other).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(state.label_posts.len(), 1);
        assert_eq!(state.comment_posts.len(), 2);
        let body = &state.comment_posts[1];
        assert!(body.contains("<!-- meloetta:blocked reason=review_pull_blocked -->"));
        assert!(body.contains("Meloetta (orchestrateur)"));
        assert!(body.contains("PR indisponible pour la revue (`review_pull_blocked`)"));
        assert!(!body.contains("Extrait :"));
    }

    let claude = BlockedReport {
        agent_kind: Some(AgentKind::Claude),
        reason: "claude_permission_denied".into(),
        excerpt: Some("Bash denied sk-ant-example-token".into()),
    };
    publisher.report_blocked(&ticket, &claude).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(state.comment_posts.len(), 3);
        let body = &state.comment_posts[2];
        assert!(body.contains("Claude (`claude`)"));
        assert!(body.contains("Action refusée par Claude (`claude_permission_denied`)"));
        assert!(body.contains("Bash denied [REDACTED]"));
        assert!(!body.contains("sk-ant-example-token"));
    }

    // max_failures_reached formats its dedicated French label and marker.
    let limit = BlockedReport {
        agent_kind: Some(AgentKind::Codex),
        reason: "max_failures_reached".into(),
        excerpt: Some("https://github.com/monzey/meloetta/actions/runs/99".into()),
    };
    publisher.report_blocked(&ticket, &limit).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(state.comment_posts.len(), 4);
        let body = &state.comment_posts[3];
        assert!(body.contains("<!-- meloetta:blocked reason=max_failures_reached -->"));
        assert!(body.contains("Plafond d’échecs consécutifs atteint (`max_failures_reached`)"));
        assert!(body.contains("https://github.com/monzey/meloetta/actions/runs/99"));
    }
}

#[tokio::test]
async fn report_blocked_supports_label_only_comment_only_skips_closed_and_surfaces_api_errors() {
    use crate::agent::BlockedReport;
    use crate::workflow::{AgentKind, GitHubBlockedSettings};

    let ticket = review_ticket(true);
    let report = BlockedReport {
        agent_kind: Some(AgentKind::Grok),
        reason: "grok_permission_denied".into(),
        excerpt: Some("tool refused".into()),
    };

    // Label only: never reads or posts comments.
    let (publisher, api) = blocked_publisher(
        Some(GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: false,
        }),
        BlockedApiState {
            issue_state: "open".into(),
            labels: vec!["meloetta".into()],
            ..Default::default()
        },
    );
    publisher.report_blocked(&ticket, &report).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(state.label_posts.len(), 1);
        assert_eq!(state.comment_reads, 0);
        assert!(state.comment_posts.is_empty());
    }

    // Comment only: never posts labels.
    let (publisher, api) = blocked_publisher(
        Some(GitHubBlockedSettings {
            label: None,
            status: None,
            comment: true,
        }),
        BlockedApiState {
            issue_state: "open".into(),
            labels: vec!["meloetta".into()],
            ..Default::default()
        },
    );
    publisher.report_blocked(&ticket, &report).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert!(state.label_posts.is_empty());
        assert_eq!(state.comment_posts.len(), 1);
    }

    // Closed issue: never adds label or comment.
    let (publisher, api) = blocked_publisher(
        Some(GitHubBlockedSettings {
            label: Some("meloetta-blocked".into()),
            status: None,
            comment: true,
        }),
        BlockedApiState {
            issue_state: "closed".into(),
            labels: vec!["meloetta".into()],
            ..Default::default()
        },
    );
    publisher.report_blocked(&ticket, &report).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert!(state.label_posts.is_empty());
        assert!(state.comment_posts.is_empty());
        assert_eq!(state.comment_reads, 0);
    }

    // API failure on label or comment returns an explicit error.
    for (method, suffix) in [
        (Method::POST, "/labels"),
        (Method::GET, "/comments"),
        (Method::POST, "/comments"),
    ] {
        let (publisher, _) = blocked_publisher(
            Some(GitHubBlockedSettings {
                label: Some("meloetta-blocked".into()),
                status: None,
                comment: true,
            }),
            BlockedApiState {
                issue_state: "open".into(),
                labels: vec!["meloetta".into()],
                fail_on: Some((method, suffix)),
                ..Default::default()
            },
        );
        assert!(publisher.report_blocked(&ticket, &report).await.is_err());
    }
}

#[derive(Default)]
struct ProjectPublishApiState {
    pr_draft: bool,
    current_status: String,
    fail_status_mutation: bool,
    status_mutations: Vec<String>,
    comment_posts: Vec<String>,
    missing_option: bool,
}

struct ProjectPublishApi {
    state: std::sync::Mutex<ProjectPublishApiState>,
    commit: String,
}

impl Api for ProjectPublishApi {
    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_> {
        let path = url.path().to_owned();
        Box::pin(async move {
            let mut state = self.state.lock().unwrap();
            if method == Method::GET && path == "/repos/test/repo" {
                return Ok(json!({"full_name": "test/repo", "archived": false}));
            }
            if method == Method::GET && path == "/repos/test/repo/branches/main" {
                return Ok(json!({"name": "main"}));
            }
            if method == Method::GET && path.ends_with("/issues/2") {
                return Ok(json!({
                    "id": 9002,
                    "number": 2,
                    "state": "open",
                    "labels": [],
                    "pull_request": null
                }));
            }
            if method == Method::GET && path.ends_with("/issues/2/comments") {
                return Ok(json!([]));
            }
            if method == Method::POST && path.ends_with("/issues/2/comments") {
                let body = payload.unwrap()["body"].as_str().unwrap().to_owned();
                state.comment_posts.push(body);
                return Ok(json!({"id": 777}));
            }
            if method == Method::GET && path.ends_with("/pulls") {
                return Ok(json!([{
                    "number": 11,
                    "node_id": "PR_11",
                    "state": "open",
                    "draft": state.pr_draft,
                    "mergeable": true,
                    "mergeable_state": "clean",
                    "html_url": "https://github.com/test/repo/pull/11",
                    "body": format!("<!-- meloetta:review -->\nIssue: https://github.com/test/repo/issues/2\n\nCommit: `{}`\n<!-- /meloetta:review -->", self.commit),
                    "head": { "ref": "meloetta/GH-2", "sha": self.commit, "repo": { "full_name": "test/repo" } },
                    "base": { "ref": "main", "repo": { "full_name": "test/repo" } }
                }]));
            }
            if method == Method::GET && path.ends_with("/pulls/11") {
                return Ok(json!({
                    "number": 11,
                    "node_id": "PR_11",
                    "state": "open",
                    "draft": state.pr_draft,
                    "mergeable": true,
                    "mergeable_state": "clean",
                    "html_url": "https://github.com/test/repo/pull/11",
                    "body": format!("<!-- meloetta:review -->\nIssue: https://github.com/test/repo/issues/2\n\nCommit: `{}`\n<!-- /meloetta:review -->", self.commit),
                    "head": { "ref": "meloetta/GH-2", "sha": self.commit, "repo": { "full_name": "test/repo" } },
                    "base": { "ref": "main", "repo": { "full_name": "test/repo" } }
                }));
            }
            if method == Method::GET && path.contains("/actions/workflows/ci.yml/runs") {
                return Ok(json!({
                    "workflow_runs": [{
                        "id": 501,
                        "event": "pull_request",
                        "head_repository": { "full_name": "test/repo" },
                        "head_branch": "meloetta/GH-2",
                        "head_sha": self.commit,
                        "status": "completed",
                        "conclusion": "success",
                        "pull_requests": [{ "number": 11 }],
                        "html_url": "https://github.com/test/repo/actions/runs/501"
                    }]
                }));
            }
            if method == Method::POST && path.ends_with("/graphql") {
                let body = payload.unwrap();
                let query = body["query"].as_str().unwrap_or_default();
                if query.contains("markPullRequestReadyForReview") {
                    state.pr_draft = false;
                    return Ok(json!({
                        "data": {
                            "markPullRequestReadyForReview": {
                                "pullRequest": {
                                    "number": 11,
                                    "state": "OPEN",
                                    "baseRefName": "main",
                                    "headRefName": "meloetta/GH-2",
                                    "headRefOid": self.commit,
                                    "isDraft": false,
                                    "repository": { "nameWithOwner": "test/repo" },
                                    "headRepository": { "nameWithOwner": "test/repo" }
                                }
                            }
                        }
                    }));
                }
                if query.contains("updateProjectV2ItemFieldValue") {
                    if state.fail_status_mutation {
                        return Err("GitHub returned HTTP 502".into());
                    }
                    let option_id = body["variables"]["optionId"].as_str().unwrap().to_owned();
                    let next_name = match option_id.as_str() {
                        "opt_review" => "In Review",
                        "opt_blocked" => "Blocked",
                        "opt_todo" => "Todo",
                        _ => "Unknown",
                    };
                    state.current_status = next_name.into();
                    state.status_mutations.push(option_id);
                    return Ok(json!({
                        "data": {
                            "updateProjectV2ItemFieldValue": {
                                "projectV2Item": { "id": "PVTI_2" }
                            }
                        }
                    }));
                }
                if query.contains("project: node(id: $projectId)") {
                    let mut options = vec![
                        json!({"id": "opt_todo", "name": "Todo"}),
                        json!({"id": "opt_blocked", "name": "Blocked"}),
                        json!({"id": "opt_done", "name": "Done"}),
                    ];
                    if !state.missing_option {
                        options.push(json!({"id": "opt_review", "name": "In Review"}));
                    }
                    return Ok(json!({
                        "data": {
                            "project": {
                                "id": "PVT_1",
                                "fields": {
                                    "nodes": [{
                                        "__typename": "ProjectV2SingleSelectField",
                                        "id": "PVTSSF_1",
                                        "options": options
                                    }]
                                }
                            },
                            "item": {
                                "id": "PVTI_2",
                                "isArchived": false,
                                "project": { "id": "PVT_1" },
                                "fieldValues": {
                                    "nodes": [{
                                        "__typename": "ProjectV2ItemFieldSingleSelectValue",
                                        "name": state.current_status,
                                        "optionId": "opt_current",
                                        "field": { "id": "PVTSSF_1" }
                                    }]
                                }
                            }
                        }
                    }));
                }
            }
            Err(format!("unexpected request: {method} {path}"))
        })
    }

    fn job_log(&self, _url: Url) -> LogResult<'_> {
        Box::pin(async { None })
    }
}

fn project_ticket() -> Ticket {
    Ticket {
        id: "PVTI_2".into(),
        identifier: "GH-2".into(),
        title: "Project ticket".into(),
        state: "Todo".into(),
        dispatchable: true,
        native_ref: Some(json!({
            "number": 2,
            "issue_id": 9002,
            "repository": "test/repo",
            "project_id": "PVT_1",
            "project_item_id": "PVTI_2",
            "status_field_id": "PVTSSF_1"
        })),
        ..Ticket::default()
    }
}

#[tokio::test]
async fn project_handoff_marks_pr_ready_moves_status_and_replays_idempotently() {
    use crate::workflow::GitHubReviewSettings;

    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path();
    let status = std::process::Command::new("git")
        .current_dir(repo)
        .args(["init", "-q"])
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::write(repo.join("file.txt"), "hello\n").unwrap();
    for args in [
        &["config", "user.email", "test@example.com"][..],
        &["config", "user.name", "Test"][..],
        &["add", "file.txt"][..],
        &["commit", "-q", "-m", "init"][..],
    ] {
        assert!(
            std::process::Command::new("git")
                .current_dir(repo)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    let commit = String::from_utf8(
        std::process::Command::new("git")
            .current_dir(repo)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();

    let api = Arc::new(ProjectPublishApi {
        state: std::sync::Mutex::new(ProjectPublishApiState {
            pr_draft: true,
            current_status: "Todo".into(),
            fail_status_mutation: true,
            ..Default::default()
        }),
        commit: commit.clone(),
    });
    let mut publisher = Publisher::with_api(
        "https://api.github.com/",
        "test/repo",
        "main",
        WRITE_TOKEN.into(),
        READ_TOKEN,
    )
    .unwrap()
    .with_review(GitHubReviewSettings {
        automatic: None,
        label: None,
        status: Some("In Review".into()),
        workflow: "ci.yml".into(),
    })
    .with_project_states(vec!["todo".into()], vec!["done".into()]);
    publisher.api = api.clone();

    let ticket = project_ticket();
    // First attempt marks PR ready, fails on status mutation
    let err = publisher
        .handoff(&ticket, repo, &json!({"commit": commit}), |_| {}, |_| {})
        .await
        .unwrap_err();
    assert!(err.contains("update_status"), "unexpected err: {err}");
    assert!(!api.state.lock().unwrap().pr_draft);

    // Replay succeeds and moves card to In Review
    api.state.lock().unwrap().fail_status_mutation = false;
    let url = publisher
        .handoff(&ticket, repo, &json!({"commit": commit}), |_| {}, |_| {})
        .await
        .unwrap();
    assert_eq!(url, "https://github.com/test/repo/pull/11");
    assert_eq!(api.state.lock().unwrap().current_status, "In Review");
    assert_eq!(
        api.state.lock().unwrap().status_mutations,
        vec!["opt_review"]
    );

    // Second replay is idempotent (no additional mutation)
    let url = publisher
        .handoff(&ticket, repo, &json!({"commit": commit}), |_| {}, |_| {})
        .await
        .unwrap();
    assert_eq!(url, "https://github.com/test/repo/pull/11");
    assert_eq!(api.state.lock().unwrap().status_mutations.len(), 1);
}

#[tokio::test]
async fn project_report_blocked_moves_status_and_posts_optional_comment() {
    use crate::{
        agent::BlockedReport,
        workflow::{AgentKind, GitHubBlockedSettings},
    };

    let api = Arc::new(ProjectPublishApi {
        state: std::sync::Mutex::new(ProjectPublishApiState {
            current_status: "Todo".into(),
            ..Default::default()
        }),
        commit: "a".repeat(40),
    });
    let mut publisher = Publisher::with_api(
        "https://api.github.com/",
        "test/repo",
        "main",
        WRITE_TOKEN.into(),
        READ_TOKEN,
    )
    .unwrap()
    .with_blocked(GitHubBlockedSettings {
        label: None,
        status: Some("Blocked".into()),
        comment: true,
    })
    .with_project_states(vec!["todo".into()], vec!["done".into()]);
    publisher.api = api.clone();

    let ticket = project_ticket();
    let report = BlockedReport {
        agent_kind: Some(AgentKind::Codex),
        reason: "max_failures_reached".into(),
        excerpt: Some("build failed".into()),
    };
    publisher.report_blocked(&ticket, &report).await.unwrap();
    {
        let state = api.state.lock().unwrap();
        assert_eq!(state.current_status, "Blocked");
        assert_eq!(state.status_mutations, vec!["opt_blocked"]);
        assert_eq!(state.comment_posts.len(), 1);
    }

    // Replaying report_blocked is idempotent on status mutation
    publisher.report_blocked(&ticket, &report).await.unwrap();
    assert_eq!(api.state.lock().unwrap().status_mutations.len(), 1);
}

#[tokio::test]
async fn automatic_review_gates_handoff_and_restricts_reviewer_tools() {
    let fixture = Fixture::for_tracker("test/project", "feature/cart");
    let mut publisher = fake_publisher(&fixture.github, true)
        .with_policy(
            crate::workflow::BranchPolicy {
                sources: vec!["feature/".into()],
                targets: vec!["dev*".into()],
            },
            fixture.temp.path(),
        )
        .unwrap();
    publisher.review.as_mut().unwrap().automatic = Some(crate::workflow::AutomaticReviewSettings {
        agent: crate::workflow::AgentKind::Codex,
        fallback: Vec::new(),
        instructions: "audit".into(),
        max_rounds: 2.try_into().unwrap(),
    });
    let ticket = review_ticket(true);
    let args = json!({"commit":fixture.commit,"source":"feature/cart","target":"develop","summary":"Review","checks":"OK"});
    let target = publisher
        .publish(&ticket, &fixture.cwd, &args)
        .await
        .unwrap();
    {
        let mut state = fixture.github.state.lock().unwrap();
        state.label = true;
        state.ci = Some("success");
        state.pull.as_mut().unwrap()["draft"] = json!(false);
    }
    assert_eq!(publisher.ready_reviews().await.unwrap().len(), 1);
    let mut tracked = None;
    assert!(
        publisher
            .handoff(
                &ticket,
                &fixture.cwd,
                &json!({"commit":fixture.commit}),
                |target| tracked = Some(target),
                |_| {}
            )
            .await
            .unwrap_err()
            .starts_with("automatic_review_pending")
    );
    assert_eq!(tracked.unwrap().number, target.number);
    assert_eq!(
        publisher
            .inspect_review(&ticket, &fixture.cwd, &target)
            .await
            .outcome,
        ReviewOutcome::Ready
    );
    let run = Run {
        prepared: Default::default(),
        key: 1,
        agent_kind: crate::workflow::AgentKind::Codex,
        ticket,
        cwd: fixture.cwd.clone(),
        review_target: Some(target),
        prompt: String::new(),
        max_turns: 1,
        secrets: Default::default(),
    };
    let (events, _) = mpsc::unbounded_channel();
    let mut session = PublicationSession::default();
    assert!(
        session
            .call(&publisher, &run, &events, TOOL_NAME, &args)
            .await
            .is_err()
    );
    let mut decision = json!({"commit":"a".repeat(40),"verdict":"approve","observations":"OK"});
    assert!(
        session
            .call(&publisher, &run, &events, HANDOFF_TOOL, &decision)
            .await
            .is_err()
    );
    decision["commit"] = json!(fixture.commit);
    session
        .call(&publisher, &run, &events, HANDOFF_TOOL, &decision)
        .await
        .unwrap();
    assert!(matches!(session.handed_off, Some(Outcome::Reviewed { .. })));
    assert!(session.take_outcome(false).is_none());
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.ready_mutations, 0);
    assert!(state.label);
}

#[tokio::test]
async fn agent_branch_survives_restart_and_can_be_registered_without_writes() {
    let f = Fixture::for_tracker("other/issues", "feature/cart");
    let policy = crate::workflow::BranchPolicy {
        sources: vec!["feature/".into(), "hotfix/".into()],
        targets: vec!["main".into(), "develop".into(), "release/stable".into()],
    };
    let publisher = || {
        fake_publisher(&f.github, true)
            .with_policy(policy.clone(), f.temp.path())
            .unwrap()
    };
    let ticket = review_ticket(true);
    for (source, target) in [
        ("feature/cart", "main"),
        ("feature/cart", "develop"),
        ("hotfix/cart", "main"),
    ] {
        let flow = Fixture::for_tracker("test/project", source);
        let host = fake_publisher(&flow.github, true)
            .with_policy(policy.clone(), flow.temp.path())
            .unwrap();
        let args = json!({"source":source,"target":target,"commit":flow.commit,"body":"delivery"});
        host.publish(&ticket, &flow.cwd, &args).await.unwrap();
        assert_eq!(host.resume(12).unwrap().base, target);
        assert_eq!(
            flow.github.state.lock().unwrap().pull.as_ref().unwrap()["base"]["ref"],
            target
        );
    }
    for (source, target) in [
        ("main", "develop"),
        ("feature/../main", "main"),
        ("feature/cart", "private"),
    ] {
        assert!(publisher().select(12, source, target).is_err());
    }
    let mut args =
        json!({"commit":f.commit,"source":"feature/cart","target":"release/stable","body":"Cart"});
    let target = publisher().publish(&ticket, &f.cwd, &args).await.unwrap();
    assert_eq!(publisher().resume(12).unwrap().branch(12), "feature/cart");
    args.as_object_mut().unwrap().remove("body");
    args["pull_number"] = json!(27);
    let external = tempfile::tempdir().unwrap();
    let other = fake_publisher(&f.github, true)
        .with_policy(policy.clone(), external.path())
        .unwrap();
    let original = f.github.state.lock().unwrap().pull.clone().unwrap();
    for field in [
        "/body",
        "/head/repo/full_name",
        "/base/repo/full_name",
        "/state",
        "/number",
    ] {
        let mut invalid = original.clone();
        *invalid.pointer_mut(field).unwrap() = json!("foreign");
        f.github.state.lock().unwrap().pull = Some(invalid);
        assert!(other.publish(&ticket, &f.cwd, &args).await.is_err());
        assert!(other.resume(12).unwrap().binding.is_none());
    }
    f.github.state.lock().unwrap().pull = Some(original);
    f.github.state.lock().unwrap().wrong_head_on = Some(Method::GET);
    assert!(other.publish(&ticket, &f.cwd, &args).await.is_err());
    f.github.state.lock().unwrap().wrong_head_on = None;
    assert_eq!(
        other.publish(&ticket, &f.cwd, &args).await.unwrap().number,
        target.number
    );
    let restarted = fake_publisher(&f.github, true)
        .with_policy(policy, external.path())
        .unwrap();
    let feedback: Value = serde_json::from_str(
        &restarted
            .feedback(&ticket, &json!({}), |_| {})
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(feedback["source"], "feature/cart");
    assert_eq!(feedback["publication_verified"], true);
    assert!(matches!(
        restarted
            .follow_review(&ticket, &f.cwd, &target)
            .await
            .outcome,
        ReviewOutcome::Waiting
    ));
    args["target"] = json!("main");
    assert!(other.publish(&ticket, &f.cwd, &args).await.is_err());
    let state = f.github.state.lock().unwrap();
    assert_eq!((state.create_attempts, state.update_attempts), (1, 0));
}

#[tokio::test]
async fn workspace_start_and_available_targets_are_independent() {
    let f = Fixture::new();
    let remote = f.github.remote.to_str().unwrap();
    git_fixture(
        &f.cwd,
        &["push", "-q", remote, "HEAD:refs/heads/release/stable"],
    );
    let develop = commit_fixture(&f.cwd, "develop changes");
    git_fixture(&f.cwd, &["push", "-q", remote, "HEAD:refs/heads/develop"]);
    let host = fake_publisher(&f.github, false)
        .with_policy(
            crate::workflow::BranchPolicy {
                sources: vec!["feature/".into()],
                targets: vec!["develop".into(), "feat-*".into()],
            },
            f.temp.path(),
        )
        .unwrap();
    git_fixture(
        &f.cwd,
        &["push", "-q", remote, "HEAD:refs/heads/feat-other"],
    );
    host.sync(&f.cwd).await.unwrap();
    assert_eq!(git_ref(&f.cwd, "refs/remotes/meloetta/feat-other"), None);
    let args = json!({"target":"feat-dashboard"});
    let ticket = review_ticket(true);
    assert!(host.prepare_target(&ticket, &f.cwd, &args).await.is_err());
    git_fixture(
        &f.cwd,
        &["push", "-q", remote, "HEAD:refs/heads/feat-dashboard"],
    );
    std::fs::write(f.cwd.join("local"), "keep").unwrap();
    let local = host.prepare_target(&ticket, &f.cwd, &args).await.unwrap();
    assert_eq!(local, "refs/remotes/meloetta/feat-dashboard");
    assert_eq!(git_ref(&f.cwd, &local), Some(f.commit.clone()));
    assert_eq!(
        std::fs::read_to_string(f.cwd.join("local")).unwrap(),
        "keep"
    );
    assert!(host.resume(12).unwrap().binding.is_none());
    assert_eq!(git_ref(&f.cwd, "HEAD"), Some(f.commit));
    assert_eq!(
        git_ref(&f.cwd, "refs/remotes/meloetta/develop"),
        Some(develop)
    );
}

#[tokio::test]
async fn migrate_existing_pull_then_reject_unrelated_branch_and_corrupt_state() {
    let f = Fixture::new();
    let ticket = review_ticket(true);
    let args = json!({"commit":f.commit,"body":"existing"});
    fake_publisher(&f.github, true)
        .publish(&ticket, &f.cwd, &args)
        .await
        .unwrap();
    let host = fake_publisher(&f.github, true)
        .with_policy(
            crate::workflow::BranchPolicy {
                sources: vec!["meloetta/GH-{issue}".into(), "feature/".into()],
                targets: vec!["release/stable".into()],
            },
            f.temp.path(),
        )
        .unwrap();
    let other =
        json!({"commit":f.commit,"source":"feature/new","target":"release/stable","body":"other"});
    assert!(host.publish(&ticket, &f.cwd, &other).await.is_err());
    host.feedback(&ticket, &json!({}), |_| {}).await.unwrap();
    assert_eq!(host.resume(12).unwrap().binding.unwrap().number, Some(27));
    assert!(host.publish(&ticket, &f.cwd, &other).await.is_err());
    std::fs::write(host.registry.as_ref().unwrap().join("12.json"), "invalid").unwrap();
    assert!(host.feedback(&ticket, &json!({}), |_| {}).await.is_err());
    assert_eq!(f.github.state.lock().unwrap().create_attempts, 1);
}

#[tokio::test]
async fn fork_publication_registration_revision_and_scope() {
    let f = Fixture::new();
    let upstream = f.temp.path().join("upstream");
    git_fixture(&f.cwd, &["init", "--bare", upstream.to_str().unwrap()]);
    // The target repository must already contain the base. Publication refreshes
    // it there before pushing the source branch to the fork only.
    git_fixture(
        &f.cwd,
        &[
            "push",
            "-q",
            upstream.to_str().unwrap(),
            "HEAD:refs/heads/release/stable",
        ],
    );
    let publisher = |root: &Path| {
        let mut host = fake_publisher(&f.github, true)
            .with_head_repository("alice/project", Some("fork-token".into()))
            .unwrap()
            .with_policy(None, root)
            .unwrap();
        host.remote = upstream.to_str().unwrap().into();
        let fork = host.fork.as_mut().unwrap();
        fork.remote = f.github.remote.to_str().unwrap().into();
        fork.api = f.github.clone();
        host
    };
    let ticket = review_ticket(true);
    let args = json!({"commit":f.commit,"body":"delivery"});
    let root = f.temp.path();
    f.github.state.lock().unwrap().fork_root = Some(2);
    assert!(
        publisher(root)
            .publish(&ticket, &f.cwd, &args)
            .await
            .is_err()
    );
    assert!(git_ref(&f.github.remote, HEAD_BRANCH).is_none());
    f.github.state.lock().unwrap().fork_root = Some(1);
    for _ in 0..2 {
        assert_eq!(
            publisher(root)
                .publish(&ticket, &f.cwd, &args)
                .await
                .unwrap()
                .number,
            27
        );
    }
    assert!(git_ref(&upstream, HEAD_BRANCH).is_none());
    assert_eq!(f.github.state.lock().unwrap().create_attempts, 1);
    assert!(
        fake_publisher(&f.github, true)
            .with_policy(None, root)
            .unwrap()
            .resume(12)
            .is_err()
    );
    let external = tempfile::tempdir().unwrap();
    let register = json!({"commit":f.commit,"source":f.github.branch,"target":"release/stable","pull_number":27});
    for (repo, wrong) in [
        ("other/project", false),
        ("alice/project", true),
        ("alice/project", false),
    ] {
        {
            let mut state = f.github.state.lock().unwrap();
            state.pull.as_mut().unwrap()["head"]["repo"]["full_name"] = json!(repo);
            state.wrong_head_on = wrong.then_some(Method::GET);
        }
        assert_eq!(
            publisher(external.path())
                .publish(&ticket, &f.cwd, &register)
                .await
                .is_ok(),
            repo == "alice/project" && !wrong
        );
    }
    let next = commit_fixture(&f.cwd, "revision");
    publisher(root)
        .publish(&ticket, &f.cwd, &json!({"commit":next,"body":"revision"}))
        .await
        .unwrap();
    assert_eq!(git_ref(&f.github.remote, HEAD_BRANCH), Some(next.clone()));
    let feedback: Value = serde_json::from_str(
        &publisher(root)
            .feedback(&ticket, &json!({}), |_| {})
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(feedback["commit"], next);
    assert_eq!(feedback["repository"], "test/project");
    assert_eq!(feedback["head_repository"], "alice/project");
    assert_eq!(feedback["publication_verified"], true);
    assert!(git_ref(&upstream, HEAD_BRANCH).is_none());
    f.github.state.lock().unwrap().ci = Some("absent");
    let waiting: Value = serde_json::from_str(
        &publisher(root)
            .feedback(&ticket, &json!({}), |_| {})
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(waiting["ci"]["status"], "pending");
    assert!(waiting["ci"]["run_url"].is_null());
    let detail = waiting["ci"]["detail"].as_str().unwrap();
    assert!(detail.contains("approve Actions"));
    assert!(detail.contains("secrets"));
    assert!(detail.contains("does not widen permissions"));
}

#[test]
fn same_repository_head_is_unqualified_and_same_owner_sets_head_repo() {
    assert_eq!(
        pull_head("org/app", "org/app", "meloetta/GH-1"),
        ("meloetta/GH-1".into(), None)
    );
    assert_eq!(
        pull_head("org/app", "monzey/app", "task-1"),
        ("monzey:task-1".into(), None)
    );
    assert_eq!(
        pull_head("org/app", "org/fork", "task-1"),
        ("org:task-1".into(), Some("fork"))
    );
}

#[test]
fn head_credential_is_rejected_unless_it_is_dedicated_to_a_distinct_repository() {
    let fixture = Fixture::new();
    let publisher = fake_publisher(&fixture.github, false);
    assert!(publisher.fork.is_none());
    assert!(
        fake_publisher(&fixture.github, false)
            .with_head_repository("test/project", None)
            .unwrap()
            .fork
            .is_none()
    );
    assert!(
        fake_publisher(&fixture.github, false)
            .with_head_repository("test/project", Some("fork-token".into()))
            .is_err()
    );
    assert!(
        fake_publisher(&fixture.github, false)
            .with_head_repository("alice/project", Some(String::new()))
            .is_err()
    );
    assert!(
        fake_publisher(&fixture.github, false)
            .with_head_repository("alice/project", Some(READ_TOKEN.into()))
            .is_err()
    );
    let fork = fake_publisher(&fixture.github, false)
        .with_head_repository("alice/project", Some("fork-token".into()))
        .unwrap();
    assert_eq!(fork.fork.as_ref().unwrap().repository, "alice/project");
    assert_eq!(fork.fork.as_ref().unwrap().token.as_ref(), "fork-token");
    let reused = fake_publisher(&fixture.github, false)
        .with_head_repository("alice/project", None)
        .unwrap();
    assert_eq!(reused.fork.as_ref().unwrap().token.as_ref(), WRITE_TOKEN);
}

#[test]
fn historical_same_repository_binding_remains_readable() {
    let fixture = Fixture::new();
    let host = fake_publisher(&fixture.github, true)
        .with_policy(None, fixture.temp.path())
        .unwrap();
    let dir = host.registry.clone().unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("12.json");
    std::fs::write(
        &path,
        format!(
            r#"{{"repository":"test/project","source":"meloetta/GH-12","target":"release/stable","number":27,"commit":"{}"}}"#,
            fixture.commit
        ),
    )
    .unwrap();
    let resumed = host.resume(12).unwrap();
    assert_eq!(resumed.binding.as_ref().unwrap().number, Some(27));
    assert_eq!(resumed.branch(12), "meloetta/GH-12");
    std::fs::write(
        &path,
        format!(
            r#"{{"repository":"test/project","head_repository":"alice/project","source":"meloetta/GH-12","target":"release/stable","number":27,"commit":"{}"}}"#,
            fixture.commit
        ),
    )
    .unwrap();
    assert!(host.resume(12).is_err());
}

#[test]
fn explicit_prefixes_are_literal_and_protected() {
    let f = Fixture::new();
    let policy = |rule: &str| {
        fake_publisher(&f.github, false).with_policy(
            crate::workflow::BranchPolicy {
                sources: vec!["task-{issue}-*".into(), "FEAT-*".into()],
                targets: vec![rule.into()],
            },
            f.temp.path(),
        )
    };
    for bad in ["*", "feat-**", "fe*at", "../*", "refs/heads/*"] {
        assert!(policy(bad).is_err());
    }
    let host = policy("feat-*").unwrap();
    assert!(
        host.clone()
            .select(12, "task-12-cart", "feat-dashboard")
            .is_ok()
    );
    for target in ["feat-", "feat-../x", "feat-*", "other"] {
        assert!(host.clone().select(12, "task-12-cart", target).is_err());
    }
    assert!(
        host.clone()
            .select(12, "FEAT-other", "feat-dashboard")
            .is_err()
    );
}

#[test]
fn publish_tool_accepts_a_target_only_fetch() {
    let spec = Publisher::tool_spec();
    let description = spec["description"].as_str().unwrap();
    assert!(description.contains("refs/remotes/meloetta"));
    assert_eq!(spec["inputSchema"]["required"], json!(["target"]));
    let forms = spec["inputSchema"]["oneOf"].as_array().unwrap();
    assert!(forms.iter().any(|form| form["maxProperties"] == json!(1)));
    assert!(forms.iter().any(|form| {
        form["required"].as_array().is_some_and(|required| {
            required.contains(&json!("commit")) && required.contains(&json!("body"))
        })
    }));
}

#[tokio::test]
async fn late_prefix_target_is_fetched_published_and_kept_on_resume() {
    let f = Fixture::for_tracker("test/project", "feature/cart");
    let remote = f.github.remote.to_str().unwrap();
    let target_ref = "refs/remotes/meloetta/feat-dashboard";
    git_fixture(
        &f.cwd,
        &["push", "-q", remote, "HEAD:refs/heads/feat-other"],
    );
    let host = fake_publisher(&f.github, true)
        .with_policy(
            crate::workflow::BranchPolicy {
                sources: vec!["feature/".into(), "task-{issue}-*".into()],
                targets: vec!["develop".into(), "feat-*".into()],
            },
            f.temp.path(),
        )
        .unwrap();
    host.sync(&f.cwd).await.unwrap();
    assert_eq!(git_ref(&f.cwd, "HEAD"), Some(f.commit.clone()));
    assert_eq!(
        git_ref(&f.cwd, "refs/remotes/meloetta/develop"),
        Some(f.commit.clone())
    );
    assert_eq!(git_ref(&f.cwd, "refs/remotes/meloetta/feat-other"), None);
    assert_eq!(git_ref(&f.cwd, target_ref), None);

    let ticket = review_ticket(true);
    std::fs::write(f.cwd.join("local"), "keep").unwrap();
    let absent = host
        .prepare_target(&ticket, &f.cwd, &json!({"target": "feat-dashboard"}))
        .await
        .unwrap_err();
    assert!(absent.contains("fetch_base"), "{absent}");
    assert_eq!(
        std::fs::read_to_string(f.cwd.join("local")).unwrap(),
        "keep"
    );
    let outside = host
        .prepare_target(&ticket, &f.cwd, &json!({"target": "other"}))
        .await
        .unwrap_err();
    assert!(outside.starts_with("request:"), "{outside}");

    git_fixture(
        &f.cwd,
        &["push", "-q", remote, "HEAD:refs/heads/feat-dashboard"],
    );
    let (events, _received) = mpsc::unbounded_channel();
    let run = Run {
        prepared: Default::default(),
        key: 1,
        agent_kind: crate::workflow::AgentKind::Codex,
        ticket: ticket.clone(),
        cwd: f.cwd.clone(),
        review_target: None,
        prompt: String::new(),
        max_turns: 1,
        secrets: Default::default(),
    };
    let mut session = PublicationSession::default();
    let fetched = session
        .call(
            &host,
            &run,
            &events,
            TOOL_NAME,
            &json!({"target": "feat-dashboard"}),
        )
        .await
        .unwrap();
    assert_eq!(fetched, target_ref);
    assert!(!session.publication_requested);
    assert_eq!(git_ref(&f.cwd, target_ref), Some(f.commit.clone()));
    assert_eq!(git_ref(&f.cwd, "refs/remotes/meloetta/feat-other"), None);
    assert!(host.resume(12).unwrap().binding.is_none());
    assert_eq!(f.github.state.lock().unwrap().create_attempts, 0);

    let mut args = json!({
        "source": "feature/cart",
        "target": "feat-missing",
        "commit": f.commit,
        "body": "Delivery"
    });
    let missing = host.publish(&ticket, &f.cwd, &args).await.unwrap_err();
    assert!(missing.contains("destination"), "{missing}");
    assert_eq!(f.github.state.lock().unwrap().create_attempts, 0);
    assert!(git_ref(&f.github.remote, "refs/heads/feature/cart").is_none());
    assert_eq!(
        std::fs::read_to_string(f.cwd.join("local")).unwrap(),
        "keep"
    );

    args["target"] = json!("feat-dashboard");
    let published = host.publish(&ticket, &f.cwd, &args).await.unwrap();
    assert_eq!(published.number, 27);
    assert_eq!(
        f.github.state.lock().unwrap().pull.as_ref().unwrap()["base"]["ref"],
        "feat-dashboard"
    );
    assert_eq!(host.resume(12).unwrap().base, "feat-dashboard");
    assert_eq!(git_ref(&f.cwd, "HEAD"), Some(f.commit.clone()));

    args["target"] = json!("feat-other");
    assert!(host.publish(&ticket, &f.cwd, &args).await.is_err());
    args["target"] = json!("develop");
    assert!(host.publish(&ticket, &f.cwd, &args).await.is_err());
    {
        let state = f.github.state.lock().unwrap();
        assert_eq!((state.create_attempts, state.update_attempts), (1, 0));
    }
    args["target"] = json!("feat-dashboard");

    {
        let mut state = f.github.state.lock().unwrap();
        let pull = state.pull.as_mut().unwrap();
        pull["draft"] = json!(false);
        pull["mergeable"] = json!(false);
        pull["mergeable_state"] = json!("dirty");
        pull["base"]["sha"] = json!(f.commit);
    }
    assert_eq!(host.ready_reviews().await.unwrap().len(), 1);
    f.github.state.lock().unwrap().pull.as_mut().unwrap()["base"]["ref"] = json!("release/stable");
    assert!(host.ready_reviews().await.unwrap().is_empty());
    f.github.state.lock().unwrap().pull.as_mut().unwrap()["base"]["ref"] = json!("feat-dashboard");
    let check = host.follow_review(&ticket, &f.cwd, &published).await;
    let ReviewOutcome::Conflicting(conflict) = check.outcome else {
        panic!(
            "expected a conflict on the associated target, got {:?}",
            check.outcome
        );
    };
    assert_eq!(conflict.base, "feat-dashboard");
    assert_eq!(conflict.base_sha, f.commit);
    let feedback: serde_json::Value =
        serde_json::from_str(&host.feedback(&ticket, &json!({}), |_| {}).await.unwrap()).unwrap();
    assert_eq!(feedback["source"], "feature/cart");
    assert_eq!(feedback["target"], "feat-dashboard");
    assert_eq!(feedback["pull_request"], published.pull_url);

    let side = f.temp.path().join("side");
    git_fixture(
        &f.cwd,
        &["clone", "-q", "--no-local", ".", side.to_str().unwrap()],
    );
    std::fs::write(side.join("advance"), "target moved\n").unwrap();
    git_fixture(&side, &["add", "advance"]);
    let tip = commit_fixture(&side, "target moved");
    git_fixture(
        &side,
        &["push", "-q", remote, "HEAD:refs/heads/feat-dashboard"],
    );
    let synced = host.sync_review_base(&f.cwd, &conflict).await.unwrap();
    assert_eq!(synced, target_ref);
    assert_eq!(git_ref(&f.cwd, target_ref), Some(tip.clone()));
    assert_eq!(git_ref(&f.cwd, "HEAD"), Some(f.commit.clone()));
    assert_eq!(
        std::fs::read_to_string(f.cwd.join("local")).unwrap(),
        "keep"
    );

    let local = commit_fixture(&f.cwd, "local only");
    std::fs::write(f.cwd.join("local"), "edited").unwrap();
    git_fixture(
        &f.cwd,
        &["push", "-q", remote, ":refs/heads/feat-dashboard"],
    );
    let removed = host.sync_review_base(&f.cwd, &conflict).await.unwrap_err();
    assert!(removed.contains("fetch_base"), "{removed}");
    assert_eq!(git_ref(&f.cwd, "HEAD"), Some(local));
    assert_eq!(
        std::fs::read_to_string(f.cwd.join("local")).unwrap(),
        "edited"
    );
    assert_eq!(git_ref(&f.cwd, target_ref), Some(tip));
}
