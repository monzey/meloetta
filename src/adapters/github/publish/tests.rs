use super::*;
use crate::{
    adapters::codex::Codex,
    agent::{Agent, Outcome, Run, SessionEvent},
    workflow::{CodexSettings, ValidationSettings},
};
use std::{fs::File, sync::Mutex};
use tokio::{
    io::AsyncWriteExt,
    sync::{mpsc, watch},
};

const READ_TOKEN: &str = "fake-read-access";
const WRITE_TOKEN: &str = "fake-write-access";
const HEAD_BRANCH: &str = "refs/heads/meloetta/GH-12";

#[derive(Default)]
struct State {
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
}

struct FakeGitHub {
    remote: std::path::PathBuf,
    state: Mutex<State>,
}

impl Api for FakeGitHub {
    fn request(&self, method: Method, url: Url, payload: Option<Value>) -> ApiResult<'_> {
        Box::pin(async move {
            let mut state = self.state.lock().unwrap();
            state.requests += 1;
            let mut response = match (method.as_str(), url.path()) {
                ("GET", "/repos/test/project") => json!({
                    "full_name": if state.wrong_repository { "other/project" } else { "test/project" }
                }),
                ("GET", "/repos/test/project/branches/release%2Fstable") => json!({
                    "name": if state.wrong_base { "main" } else { "release/stable" }
                }),
                ("GET", "/repos/test/project/pulls") => {
                    let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
                    assert_eq!(query["state"], "open");
                    assert_eq!(query["head"], "test:meloetta/GH-12");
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
                ("POST", "/repos/test/project/pulls") => {
                    state.create_attempts += 1;
                    assert!(git_ref(&self.remote, HEAD_BRANCH).is_some());
                    if std::mem::take(&mut state.fail_creation) {
                        return Err("GitHub returned HTTP 503".into());
                    }
                    assert!(state.pull.is_none(), "duplicate pull request");
                    let payload = payload.unwrap();
                    assert_eq!(payload["base"], "release/stable");
                    assert_eq!(payload["head"], "meloetta/GH-12");
                    let mut pull = pull("release/stable");
                    pull["body"] = payload["body"].clone();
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
                    let payload = payload.unwrap();
                    assert_eq!(payload.as_object().unwrap().len(), 1);
                    let body = payload["body"].as_str().unwrap();
                    assert!(body.contains(&git_ref(&self.remote, HEAD_BRANCH).unwrap()));
                    let pull = state.pull.as_mut().unwrap();
                    pull["body"] = payload["body"].clone();
                    pull.clone()
                }
                _ => panic!("unexpected GitHub request: {url}"),
            };
            if url.path() == "/repos/test/project/pulls/27" || method == Method::POST {
                response["head"]["sha"] = if state.wrong_head_on.as_ref() == Some(&method) {
                    json!("0".repeat(40))
                } else {
                    json!(git_ref(&self.remote, HEAD_BRANCH).unwrap())
                };
            }
            Ok(response)
        })
    }
}

fn pull(base: &str) -> Value {
    json!({
        "number": 27, "state": "open",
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

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let cwd = temp.path().join("ticket");
        let remote = temp.path().join("github");
        for dir in [&cwd, &remote] {
            std::fs::create_dir(dir).unwrap();
        }
        git_fixture(&cwd, &["init", "-q", "--template="]);
        git_fixture(&remote, &["init", "-q", "--bare", "--template="]);
        let commit = commit_fixture(&cwd, "test change");
        let github = Arc::new(FakeGitHub {
            remote: remote.clone(),
            state: Mutex::default(),
        });
        let mut publisher = Publisher::new(
            "test/project",
            "release/stable",
            WRITE_TOKEN.into(),
            READ_TOKEN,
        )
        .unwrap();
        publisher.api = github.clone();
        publisher.remote = remote.to_str().unwrap().into();
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fake_publish_app_server.sh"
        );
        let agent = Codex::new(
            CodexSettings {
                command: format!("bash '{script}'"),
                read_timeout_ms: 2_000,
                turn_timeout_ms: 10_000,
            },
            "MELOETTA_TEST_SECRET".into(),
        )
        .with_publisher(publisher);
        Self {
            temp,
            cwd,
            commit,
            github,
            agent,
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

    async fn run(&self, calls: &[Value], expected: Outcome) -> Vec<Value> {
        for name in ["tool-results", "protocol-received"] {
            let _ = std::fs::remove_file(self.cwd.join(name));
        }
        let frames: String = calls.iter().map(|call| format!("{call}\n")).collect();
        std::fs::write(self.cwd.join("tool-calls"), frames).unwrap();
        let (_stop, receiver) = watch::channel(false);
        let (events, mut received) = mpsc::unbounded_channel();
        let run = self.agent.run(
            Run {
                key: 1,
                cwd: self.cwd.clone(),
                prompt: "fixture".into(),
                max_turns: if expected == Outcome::HandedOff { 2 } else { 1 },
                ticket: Ticket {
                    id: "321".into(),
                    identifier: "GH-12".into(),
                    state: "open".into(),
                    native_ref: Some(json!({"number": 12})),
                    ..Ticket::default()
                },
            },
            receiver,
            events,
        );
        let (result, ()) = tokio::join!(run, async {
            while let Some(event) = received.recv().await {
                if let SessionEvent::TurnCompleted { reply, .. } = event {
                    reply.send(Ok(())).unwrap();
                    return;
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
}

fn text(result: &Value) -> &str {
    result["contentItems"][0]["text"].as_str().unwrap()
}

impl Fixture {
    fn with_validation(mut self, code: u8) -> (Self, Vec<String>) {
        std::fs::write(self.cwd.join("expect-validation"), "").unwrap();
        let bash = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join("bash"))
            .find_map(|file| file.canonicalize().ok().filter(|file| file.is_file()))
            .unwrap();
        let command = vec![
            bash.to_str().unwrap().into(),
            "-c".into(),
            format!(
                "test \"$PWD\" = / && test -z \"${{MELOETTA_TEST_SECRET+x}}\" && test \"$1\" = '{}' && test \"$2\" = '{}' || exit 125; exit {code}",
                self.cwd.display(),
                self.commit
            ),
            "fixture".into(),
        ];
        self.agent = self.agent.with_validation(ValidationSettings {
            command: command.clone(),
            timeout_ms: 2_000,
        });
        (self, command)
    }

    fn validate(&self, id: u64) -> Value {
        let mut call = self.call(id);
        call["params"]["tool"] = json!("validate_ticket");
        call["params"]["arguments"] = json!({"commit": self.commit});
        call
    }
}

#[tokio::test]
async fn validation_gates_publication_on_the_current_commit() {
    let (fixture, _) = Fixture::new().with_validation(0);
    let log_path = fixture.temp.path().join("validation.log");
    let _logs = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .json()
            .with_writer(Mutex::new(File::create(&log_path).unwrap()))
            .finish(),
    );
    let mut other_sha = fixture.call(4);
    other_sha["params"]["arguments"]["commit"] = json!("0".repeat(40));
    let mut wrong_turn = fixture.validate(8);
    wrong_turn["params"]["turnId"] = json!("other-turn");
    let mut extra_arg = fixture.validate(9);
    extra_arg["params"]["arguments"]["command"] = json!("/invalid");
    let mut wrong_head = fixture.validate(10);
    wrong_head["params"]["arguments"]["commit"] = json!("0".repeat(40));
    let replies = fixture
        .run(
            &[
                wrong_turn,
                extra_arg,
                wrong_head,
                fixture.call(2),
                fixture.validate(3),
                other_sha,
                fixture.call(5),
            ],
            Outcome::HandedOff,
        )
        .await;
    assert_eq!(
        replies
            .iter()
            .map(|reply| reply["success"].as_bool().unwrap())
            .collect::<Vec<_>>(),
        [false, false, false, false, true, false, true]
    );
    assert!(text(&replies[2]).contains("current HEAD"));
    assert!(text(&replies[4]).contains(&fixture.commit));
    assert_eq!(text(&replies[6]), "https://github.com/test/project/pull/27");
    {
        let state = fixture.github.state.lock().unwrap();
        assert_eq!(state.create_attempts, 1);
        assert_eq!(state.requests, 4);
        assert!(
            state.pull.as_ref().unwrap()["body"]
                .as_str()
                .unwrap()
                .contains("suite hôte réussie")
        );
    }
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    let reused = fixture
        .run(
            &[fixture.call(6), fixture.validate(7), fixture.call(8)],
            Outcome::HandedOff,
        )
        .await;
    assert_eq!(reused[0]["success"], false);
    assert_eq!(text(&reused[2]), text(&replies[6]));
    assert_eq!(fixture.github.state.lock().unwrap().create_attempts, 1);
    let logs = std::fs::read_to_string(log_path).unwrap();
    let published = logs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|log| log["fields"]["event"] == "publication_ready")
        .collect::<Vec<_>>();
    assert_eq!(published.len(), 2);
    for log in published {
        assert_eq!(log["fields"]["commit"], fixture.commit);
        assert_eq!(log["fields"]["url"], text(&replies[6]));
    }
}

#[tokio::test]
async fn validation_distinguishes_test_failure_and_loopback_blockage() {
    let (fixture, _) = Fixture::new().with_validation(1);
    let failed = fixture
        .run(&[fixture.validate(3), fixture.call(4)], Outcome::Completed)
        .await;
    assert_eq!(failed[0]["success"], false);
    assert!(text(&failed[0]).contains("exit 1"));
    assert_eq!(failed[1]["success"], false);
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);

    let (mut fixture, mut command) = Fixture::new().with_validation(126);
    command[2] = "printf '%s\\n' 'Operation not permitted' 'extra diagnostic' >&2; exit 126".into();
    fixture.agent = fixture.agent.with_validation(ValidationSettings {
        command: command.clone(),
        timeout_ms: 2_000,
    });
    let outcome = || Outcome::ValidationBlocked {
        command: command.clone(),
        reason: "TCP loopback probe blocked (exit 126). Operation not permitted".into(),
    };
    let blocked = fixture
        .run(&[fixture.validate(3), fixture.call(4)], outcome())
        .await;
    assert_eq!(blocked[0]["success"], false);
    assert!(text(&blocked[0]).contains("Operation not permitted"));
    assert!(!text(&blocked[0]).contains("extra diagnostic"));
    assert_eq!(blocked[1]["success"], false);
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
    std::fs::write(fixture.cwd.join("close-input"), "127").unwrap();
    fixture.run(&[fixture.validate(3)], outcome()).await;
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
}

#[tokio::test]
async fn validation_timeout_blocks_publication() {
    let (mut fixture, mut command) = Fixture::new().with_validation(0);
    command[2] = "kill -STOP $$".into();
    fixture.agent = fixture.agent.with_validation(ValidationSettings {
        command: command.clone(),
        timeout_ms: 100,
    });
    let replies = fixture
        .run(
            &[fixture.validate(3), fixture.call(4)],
            Outcome::ValidationBlocked {
                command,
                reason: "validation runner timed out".into(),
            },
        )
        .await;
    assert!(text(&replies[0]).contains("timed out"));
    assert_eq!(replies[1]["success"], false);
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
}

#[tokio::test]
async fn publish_requires_an_explicit_call_and_opens_a_review() {
    let fixture = Fixture::new();
    fixture.run(&[], Outcome::Completed).await;
    assert_eq!(fixture.github.state.lock().unwrap().requests, 0);
    assert_eq!(git_ref(&fixture.github.remote, HEAD_BRANCH), None);
    let replies = fixture.run(&[fixture.call(7)], Outcome::HandedOff).await;
    assert_eq!(replies[0]["success"], true);
    assert_eq!(text(&replies[0]), "https://github.com/test/project/pull/27");
    assert_eq!(
        git_ref(&fixture.github.remote, HEAD_BRANCH),
        Some(fixture.commit.clone())
    );
    let state = fixture.github.state.lock().unwrap();
    assert_eq!(state.create_attempts, 1);
    let body = state.pull.as_ref().unwrap()["body"].as_str().unwrap();
    for content in [
        "https://github.com/test/project/issues/12",
        "Change verified",
        "cargo test passed",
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
    let body = state.pull.as_ref().unwrap()["body"].as_str().unwrap();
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
            format!("{stage}: pull request does not point to the validated commit")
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
