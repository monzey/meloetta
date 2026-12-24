use meloetta::{
    adapters::github::project::GitHubProject,
    tracker::{Routing, Ticket, Tracker},
    workflow::{GitHubProjectProvider, OwnerType, Provider, Workflow},
};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex as StdMutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn provider(priority_field: Option<&str>) -> GitHubProjectProvider {
    let workflow = Workflow::parse(
        r#"---
tracker:
  kind: github_project
  provider:
    owner: monzey
    project_number: 3
    repository: monzey/rotom
    token: $MELOETTA_GITHUB_TOKEN
  active_states: [Todo]
  terminal_states: [Done]
workspace:
  root: /tmp/copies
  source: /tmp/source
---
test"#,
    )
    .unwrap();
    let Provider::GitHubProject(mut config) = workflow.settings.tracker.provider else {
        unreachable!()
    };
    config.priority_field = priority_field.map(str::to_owned);
    config.priority_values.insert("critique".into(), 1);
    config
}

async fn mock_server(
    responses: Vec<(&'static str, &'static str, String)>,
) -> (String, tokio::task::JoinHandle<Vec<(String, String)>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let queue = Arc::new(StdMutex::new(VecDeque::from(responses)));
    let handle = tokio::spawn(async move {
        let mut recorded = Vec::new();
        loop {
            let next = { queue.lock().unwrap().pop_front() };
            let Some((status, headers, body)) = next else {
                break;
            };
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 65536];
            let mut total = 0;
            loop {
                let n = stream.read(&mut buf[total..]).await.unwrap();
                if n == 0 {
                    break;
                }
                total += n;
                let text = String::from_utf8_lossy(&buf[..total]);
                if let Some(split) = text.find("\r\n\r\n") {
                    let header_part = &text[..split];
                    let content_len = header_part
                        .lines()
                        .find_map(|line| {
                            let (k, v) = line.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    if total >= split + 4 + content_len {
                        let req_body =
                            String::from_utf8_lossy(&buf[split + 4..split + 4 + content_len])
                                .into_owned();
                        recorded.push((header_part.to_owned(), req_body));
                        break;
                    }
                }
            }
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{headers}Connection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
        recorded
    });
    (format!("http://{addr}/"), handle)
}

fn issue_node(
    item_id: &str,
    repo: &str,
    issue_id: u64,
    number: u64,
    issue_state: &str,
    status: &str,
    priority: Option<&str>,
) -> Value {
    json!({
        "id": item_id,
        "isArchived": false,
        "statusValue": {
            "__typename": "ProjectV2ItemFieldSingleSelectValue",
            "name": status,
            "optionId": format!("opt_{status}")
        },
        "priorityValue": priority.map(|name| json!({
            "__typename": "ProjectV2ItemFieldSingleSelectValue",
            "name": name
        })),
        "content": {
            "__typename": "Issue",
            "databaseId": issue_id,
            "number": number,
            "title": format!("Issue {number}"),
            "body": "Body text",
            "state": issue_state,
            "url": format!("https://github.com/{repo}/issues/{number}"),
            "createdAt": "2026-12-19T10:00:00Z",
            "updatedAt": "2026-12-19T11:00:00Z",
            "repository": { "nameWithOwner": repo },
            "labels": { "nodes": [{ "name": "Backend" }] }
        }
    })
}

#[tokio::test]
async fn issues_by_states_paginates_filters_and_normalizes_priority_and_native_ref() {
    let page1 = json!({
        "data": {
            "organization": null,
            "user": {
                "projectV2": {
                    "id": "PVT_1",
                    "statusField": {
                        "__typename": "ProjectV2SingleSelectField",
                        "id": "PVTSSF_1",
                        "name": "Status"
                    },
                    "items": {
                        "pageInfo": { "hasNextPage": true, "endCursor": "c1" },
                        "nodes": [
                            issue_node("PVTI_1", "monzey/rotom", 101, 42, "OPEN", "Todo", Some("Critique")),
                            {
                                "id": "PVTI_draft",
                                "isArchived": false,
                                "statusValue": { "__typename": "ProjectV2ItemFieldSingleSelectValue", "name": "Todo" },
                                "content": { "__typename": "DraftIssue" }
                            },
                            {
                                "id": "PVTI_pr",
                                "isArchived": false,
                                "statusValue": { "__typename": "ProjectV2ItemFieldSingleSelectValue", "name": "Todo" },
                                "content": { "__typename": "PullRequest" }
                            },
                            issue_node("PVTI_other_repo", "monzey/bonsly", 102, 42, "OPEN", "Todo", Some("Urgent"))
                        ]
                    }
                }
            }
        },
        "errors": [{ "type": "NOT_FOUND", "message": "Could not resolve to an Organization" }]
    });
    let page2 = json!({
        "data": {
            "organization": null,
            "user": {
                "projectV2": {
                    "id": "PVT_1",
                    "statusField": {
                        "__typename": "ProjectV2SingleSelectField",
                        "id": "PVTSSF_1",
                        "name": "Status"
                    },
                    "items": {
                        "pageInfo": { "hasNextPage": false, "endCursor": null },
                        "nodes": [
                            issue_node("PVTI_2", "monzey/rotom", 103, 43, "CLOSED", "Todo", Some("Low")),
                            {
                                "id": "PVTI_archived",
                                "isArchived": true,
                                "statusValue": { "__typename": "ProjectV2ItemFieldSingleSelectValue", "name": "Todo" },
                                "content": { "__typename": "Issue", "repository": { "nameWithOwner": "monzey/rotom" } }
                            },
                            issue_node("PVTI_done", "monzey/rotom", 104, 44, "CLOSED", "Done", None)
                        ]
                    }
                }
            }
        }
    });
    let (api, requests) = mock_server(vec![
        ("200 OK", "", page1.to_string()),
        ("200 OK", "", page2.to_string()),
        // REST blocked_by for PVTI_1 (open & matching routing); PVTI_2 is CLOSED so skipped
        ("200 OK", "", "[]".into()),
    ])
    .await;

    let tracker = GitHubProject::with_api(&api, provider(Some("Priority")), "tok".into()).unwrap();
    let active = vec!["todo".into()];
    let terminal = vec!["done".into()];
    let labels = vec![];
    let routing = Routing {
        active_states: &active,
        terminal_states: &terminal,
        required_labels: &labels,
    };
    let tickets = tracker.issues_by_states(&active, routing).await.unwrap();
    assert_eq!(tickets.len(), 2);

    let first = &tickets[0];
    assert_eq!(first.id, "PVTI_1");
    assert_eq!(first.identifier, "GH-42");
    assert_eq!(first.state, "Todo");
    assert_eq!(first.priority, Some(1));
    assert!(first.dispatchable);
    assert_eq!(first.labels, vec!["backend"]);
    assert_eq!(
        first.native_ref,
        Some(json!({
            "number": 42,
            "issue_id": 101,
            "repository": "monzey/rotom",
            "project_id": "PVT_1",
            "project_item_id": "PVTI_1",
            "status_field_id": "PVTSSF_1"
        }))
    );
    assert!(tracker.can_refresh(first));

    let closed_in_todo = &tickets[1];
    assert_eq!(closed_in_todo.id, "PVTI_2");
    assert_eq!(closed_in_todo.priority, Some(4));
    assert!(!closed_in_todo.dispatchable);

    let recorded = requests.await.unwrap();
    assert_eq!(recorded.len(), 3);
    assert!(
        recorded[2]
            .0
            .contains("/repos/monzey/rotom/issues/42/dependencies/blocked_by")
    );
}

#[tokio::test]
async fn refresh_and_issue_by_identifier_handle_updates_and_omission() {
    let updated = json!({
        "data": {
            "node": {
                "__typename": "ProjectV2Item",
                "id": "PVTI_1",
                "isArchived": false,
                "project": {
                    "id": "PVT_1",
                    "statusField": { "__typename": "ProjectV2SingleSelectField", "id": "PVTSSF_1" }
                },
                "statusValue": { "__typename": "ProjectV2ItemFieldSingleSelectValue", "name": "In Review", "optionId": "opt_rev" },
                "content": {
                    "__typename": "Issue",
                    "databaseId": 101,
                    "number": 42,
                    "title": "Issue 42",
                    "body": "Body",
                    "state": "OPEN",
                    "url": "https://github.com/monzey/rotom/issues/42",
                    "createdAt": "2026-12-19T10:00:00Z",
                    "updatedAt": "2026-12-19T12:00:00Z",
                    "repository": { "nameWithOwner": "monzey/rotom" },
                    "labels": { "nodes": [] }
                }
            }
        }
    });
    let mut assigned = updated.clone();
    assigned["data"]["node"]["content"]["assignees"] =
        json!({"nodes":[{"login":"alice"},{"login":"Monzey"}]});
    let removed = json!({ "data": { "node": null } });
    let (api, _) = mock_server(vec![
        ("200 OK", "", updated.to_string()),
        ("200 OK", "", assigned.to_string()),
        ("200 OK", "", removed.to_string()),
    ])
    .await;
    let mut config = provider(None);
    config.assignee = Some("monzey".into());
    let tracker = GitHubProject::with_api(&api, config, "tok".into()).unwrap();
    let active = vec!["todo".into()];
    let terminal = vec!["done".into()];
    let labels = vec![];
    let routing = Routing {
        active_states: &active,
        terminal_states: &terminal,
        required_labels: &labels,
    };
    let ticket = Ticket {
        id: "PVTI_1".into(),
        identifier: "GH-42".into(),
        title: "Issue 42".into(),
        state: "Todo".into(),
        native_ref: Some(json!({
            "number": 42,
            "issue_id": 101,
            "repository": "monzey/rotom",
            "project_id": "PVT_1",
            "project_item_id": "PVTI_1",
            "status_field_id": "PVTSSF_1"
        })),
        ..Ticket::default()
    };

    let refreshed = tracker.refresh(&ticket, routing).await.unwrap().unwrap();
    assert_eq!(refreshed.state, "In Review");
    assert!(!refreshed.dispatchable);
    assert!(
        tracker
            .refresh(&ticket, routing)
            .await
            .unwrap()
            .unwrap()
            .dispatchable
    );
    assert!(tracker.refresh(&ticket, routing).await.unwrap().is_none());
}

#[tokio::test]
async fn blocked_by_dependencies_gate_dispatchable_and_handle_501_fallback() {
    let page = json!({
        "data": {
            "user": {
                "projectV2": {
                    "id": "PVT_1",
                    "statusField": { "__typename": "ProjectV2SingleSelectField", "id": "PVTSSF_1", "name": "Status" },
                    "items": {
                        "pageInfo": { "hasNextPage": false, "endCursor": null },
                        "nodes": [
                            issue_node("PVTI_1", "monzey/rotom", 101, 42, "OPEN", "Todo", None)
                        ]
                    }
                }
            }
        }
    });
    let open_blocker = json!([{ "id": 999, "number": 7, "state": "open" }]);
    let closed_blocker = json!([{ "id": 999, "number": 7, "state": "closed" }]);
    let (api, _) = mock_server(vec![
        ("200 OK", "", page.to_string()),
        ("200 OK", "", open_blocker.to_string()),
        ("200 OK", "", page.to_string()),
        ("200 OK", "", closed_blocker.to_string()),
        ("200 OK", "", page.to_string()),
        ("501 Not Implemented", "", "{}".into()),
    ])
    .await;
    let mut cfg = provider(None);
    cfg.owner_type = Some(OwnerType::User);
    let tracker = GitHubProject::with_api(&api, cfg, "tok".into()).unwrap();
    let active = vec!["todo".into()];
    let terminal = vec!["done".into()];
    let labels = vec![];
    let routing = Routing {
        active_states: &active,
        terminal_states: &terminal,
        required_labels: &labels,
    };

    let blocked = tracker.issues_by_states(&active, routing).await.unwrap();
    assert!(!blocked[0].dispatchable);
    assert_eq!(blocked[0].blocked_by.len(), 1);

    let unblocked = tracker.issues_by_states(&active, routing).await.unwrap();
    assert!(unblocked[0].dispatchable);

    let unsupported = tracker.issues_by_states(&active, routing).await.unwrap();
    assert!(unsupported[0].dispatchable);
    assert!(unsupported[0].blocked_by.is_empty());
}

#[tokio::test]
async fn graphql_rate_limit_and_pagination_loop_fail_atomically() {
    let limited = json!({
        "errors": [{ "type": "RATE_LIMITED", "message": "API rate limit exceeded" }]
    });
    let (api, _) = mock_server(vec![("200 OK", "", limited.to_string())]).await;
    let mut cfg = provider(None);
    cfg.owner_type = Some(OwnerType::User);
    let tracker = GitHubProject::with_api(&api, cfg, "tok".into()).unwrap();
    let active = vec!["todo".into()];
    let terminal = vec!["done".into()];
    let labels = vec![];
    let routing = Routing {
        active_states: &active,
        terminal_states: &terminal,
        required_labels: &labels,
    };
    assert_eq!(
        tracker
            .issues_by_states(&active, routing)
            .await
            .unwrap_err(),
        "GitHub GraphQL rate limited"
    );
    assert_eq!(
        tracker
            .issues_by_states(&active, routing)
            .await
            .unwrap_err(),
        "GitHub rate limit still active"
    );
}

#[tokio::test]
async fn both_trackers_read_issue_artifacts_only_during_preparation() {
    use meloetta::adapters::github::GitHub;
    for project in [false, true] {
        for (status, body) in [
            (
                "200 OK",
                r##"[{"type":"embedded_html","name":"../demo","body":"<script>test</script>"},{"type":"generic","name":"demo","body":"text"},{"type":"plan","name":"demo","body":"# Plan"},{"type":"link","url":"https://example.org"}]"##,
            ),
            ("404 Not Found", "[]"),
            ("501 Not Implemented", "[]"),
            ("429 Too Many Requests", "[]"),
            ("500 Internal Server Error", "[]"),
            ("200 OK", "{}"),
        ] {
            let (api, requests) = super::fixture(vec![
                super::response("200 OK", "", "[]"),
                super::response(status, "", body),
            ])
            .await;
            let ticket = Ticket {
                native_ref: Some(json!({"number":42})),
                description: Some("![blocked](https://evil.example/x.png)".into()),
                ..Ticket::default()
            };
            let dir = tempfile::tempdir().unwrap();
            let files = if project {
                GitHubProject::with_api(&api, provider(None), "tok".into())
                    .unwrap()
                    .materialize_attachments(&ticket, dir.path(), &|| false)
                    .await
            } else {
                GitHub::with_api(&api, "monzey/rotom", "tok".into())
                    .unwrap()
                    .materialize_attachments(&ticket, dir.path(), &|| false)
                    .await
            };
            let requests = requests.await.unwrap();
            assert!(
                requests[1].starts_with("GET /repos/monzey/rotom/issues/42/artifacts?per_page=8 ")
            );
            assert!(
                requests[1]
                    .to_lowercase()
                    .contains("authorization: bearer tok")
            );
            assert_eq!(files[0].reason, "host_rejected");
            if body.starts_with("[{") {
                assert_eq!(files.len(), 4);
                for (file, expected) in
                    files[1..]
                        .iter()
                        .zip(["<script>test</script>", "text", "# Plan"])
                {
                    assert_eq!(
                        std::fs::read_to_string(dir.path().join(&file.path)).unwrap(),
                        expected
                    );
                }
            } else {
                assert_eq!(files.len(), 1);
            }
        }
    }
}
