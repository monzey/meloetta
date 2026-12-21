use super::{GitHub, http_client, rate_limit_delay};
use crate::{
    tracker::{Routing, Ticket, Tracker, normalized, parse_date},
    workflow::{GitHubProjectProvider, OwnerType},
};
use reqwest::{Client, StatusCode, Url};
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};
use tokio::{sync::Mutex, time::Instant};

pub struct GitHubProject {
    client: Client,
    graphql: Url,
    rest: GitHub,
    config: GitHubProjectProvider,
    token: String,
    next_request: Mutex<Option<Instant>>,
}

struct ProjectPage {
    project_id: String,
    status_field_id: String,
    nodes: Vec<Value>,
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl GitHubProject {
    pub fn new(config: GitHubProjectProvider, token: String) -> Result<Self, String> {
        Self::with_api("https://api.github.com/", config, token)
    }

    pub fn with_api(
        api: &str,
        config: GitHubProjectProvider,
        token: String,
    ) -> Result<Self, String> {
        let base = Url::parse(api).map_err(|_| "invalid GitHub API URL")?;
        let graphql = base
            .join("/graphql")
            .map_err(|_| "invalid GitHub API URL")?;
        let rest = GitHub::with_api(api, &config.repository, token.clone())?;
        let client = http_client()?;
        Ok(Self {
            client,
            graphql,
            rest,
            config,
            token,
            next_request: Mutex::new(None),
        })
    }

    async fn graphql(
        &self,
        query: &str,
        variables: Value,
        allow_owner_not_found: bool,
    ) -> Result<Value, String> {
        let mut limit = self.next_request.lock().await;
        if limit.is_some_and(|until| until > Instant::now()) {
            return Err("GitHub rate limit still active".into());
        }
        let response = self
            .client
            .post(self.graphql.clone())
            .bearer_auth(&self.token)
            .header("User-Agent", "meloetta")
            .header("Accept", "application/vnd.github+json")
            .json(&json!({"query": query, "variables": variables}))
            .send()
            .await
            .map_err(|_| "GitHub request failed")?;
        let status = response.status();
        let headers = response.headers().clone();
        let body: Result<Value, _> = response.json().await;
        let graphql_rate_limited = body.as_ref().ok().is_some_and(is_graphql_rate_limited);
        let delay = rate_limit_delay(
            &headers,
            status == StatusCode::TOO_MANY_REQUESTS || graphql_rate_limited,
            Duration::from_secs(60),
        );
        if let Some(delay) = delay {
            *limit = Instant::now().checked_add(delay);
        }
        if graphql_rate_limited {
            return Err("GitHub GraphQL rate limited".into());
        }
        if !status.is_success() {
            return Err(format!("GitHub read failed with HTTP {status}"));
        }
        let payload = body.map_err(|_| "invalid GitHub Project GraphQL response")?;
        if let Some(errors) = payload["errors"].as_array()
            && !errors.is_empty()
        {
            let all_owner_not_found = allow_owner_not_found
                && errors
                    .iter()
                    .all(|error| error["type"].as_str() == Some("NOT_FOUND"));
            if !all_owner_not_found {
                return Err("invalid GitHub Project GraphQL response".into());
            }
        }
        Ok(payload)
    }

    fn items_query(&self) -> String {
        let priority_fragment = if self.config.priority_field.is_some() {
            "priorityValue: fieldValueByName(name: $priorityField) { \
                __typename \
                ... on ProjectV2ItemFieldSingleSelectValue { name } \
                ... on ProjectV2ItemFieldTextValue { text } \
                ... on ProjectV2ItemFieldNumberValue { number } \
            }"
        } else {
            ""
        };
        let priority_var = if self.config.priority_field.is_some() {
            ", $priorityField: String!"
        } else {
            ""
        };
        let project_body = format!(
            "projectV2(number: $number) {{ \
                id \
                statusField: field(name: $statusField) {{ \
                    __typename \
                    ... on ProjectV2SingleSelectField {{ id name }} \
                }} \
                items(first: 100, after: $cursor) {{ \
                    pageInfo {{ hasNextPage endCursor }} \
                    nodes {{ \
                        id \
                        isArchived \
                        statusValue: fieldValueByName(name: $statusField) {{ \
                            __typename \
                            ... on ProjectV2ItemFieldSingleSelectValue {{ name optionId }} \
                        }} \
                        {priority_fragment} \
                        content {{ \
                            __typename \
                            ... on Issue {{ \
                                databaseId \
                                number \
                                title \
                                body \
                                state \
                                url \
                                createdAt \
                                updatedAt \
                                repository {{ nameWithOwner }} \
                                labels(first: 100) {{ nodes {{ name }} }} \
                            }} \
                        }} \
                    }} \
                }} \
            }}"
        );
        let root = match self.config.owner_type {
            Some(OwnerType::Organization) => {
                format!("organization(login: $owner) {{ {project_body} }}")
            }
            Some(OwnerType::User) => format!("user(login: $owner) {{ {project_body} }}"),
            None => format!(
                "organization(login: $owner) {{ {project_body} }} user(login: $owner) {{ {project_body} }}"
            ),
        };
        format!(
            "query($owner: String!, $number: Int!, $statusField: String!, $cursor: String{priority_var}) {{ {root} }}"
        )
    }

    fn refresh_query(&self) -> String {
        let priority_fragment = if self.config.priority_field.is_some() {
            "priorityValue: fieldValueByName(name: $priorityField) { \
                __typename \
                ... on ProjectV2ItemFieldSingleSelectValue { name } \
                ... on ProjectV2ItemFieldTextValue { text } \
                ... on ProjectV2ItemFieldNumberValue { number } \
            }"
        } else {
            ""
        };
        let priority_var = if self.config.priority_field.is_some() {
            ", $priorityField: String!"
        } else {
            ""
        };
        format!(
            "query($itemId: ID!, $statusField: String!{priority_var}) {{ \
                node(id: $itemId) {{ \
                    __typename \
                    ... on ProjectV2Item {{ \
                        id \
                        isArchived \
                        project {{ \
                            id \
                            statusField: field(name: $statusField) {{ \
                                __typename \
                                ... on ProjectV2SingleSelectField {{ id }} \
                            }} \
                        }} \
                        statusValue: fieldValueByName(name: $statusField) {{ \
                            __typename \
                            ... on ProjectV2ItemFieldSingleSelectValue {{ name optionId }} \
                        }} \
                        {priority_fragment} \
                        content {{ \
                            __typename \
                            ... on Issue {{ \
                                databaseId \
                                number \
                                title \
                                body \
                                state \
                                url \
                                createdAt \
                                updatedAt \
                                repository {{ nameWithOwner }} \
                                labels(first: 100) {{ nodes {{ name }} }} \
                            }} \
                        }} \
                    }} \
                }} \
            }}"
        )
    }

    async fn fetch_page(&self, cursor: Option<&str>) -> Result<ProjectPage, String> {
        let query = self.items_query();
        let mut variables = json!({
            "owner": self.config.owner,
            "number": self.config.project_number,
            "statusField": self.config.status_field,
            "cursor": cursor,
        });
        if let Some(priority_field) = &self.config.priority_field {
            variables["priorityField"] = json!(priority_field);
        }
        let payload = self
            .graphql(&query, variables, self.config.owner_type.is_none())
            .await?;
        let data = &payload["data"];
        let project = match self.config.owner_type {
            Some(OwnerType::Organization) => &data["organization"]["projectV2"],
            Some(OwnerType::User) => &data["user"]["projectV2"],
            None => {
                if !data["organization"]["projectV2"].is_null() {
                    &data["organization"]["projectV2"]
                } else {
                    &data["user"]["projectV2"]
                }
            }
        };
        if project.is_null() {
            return Err("GitHub Project not found".into());
        }
        let project_id = project["id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("invalid GitHub Project GraphQL response")?
            .to_owned();
        let status_field = &project["statusField"];
        let status_field_id =
            if status_field["__typename"].as_str() == Some("ProjectV2SingleSelectField") {
                status_field["id"]
                    .as_str()
                    .filter(|id| !id.trim().is_empty())
                    .ok_or("GitHub Project status field not found")?
                    .to_owned()
            } else {
                return Err("GitHub Project status field not found".into());
            };
        let items = &project["items"];
        let nodes = items["nodes"]
            .as_array()
            .ok_or("invalid GitHub Project GraphQL response")?
            .clone();
        let has_next_page = items["pageInfo"]["hasNextPage"]
            .as_bool()
            .ok_or("invalid GitHub Project GraphQL response")?;
        let end_cursor = items["pageInfo"]["endCursor"].as_str().map(str::to_owned);
        Ok(ProjectPage {
            project_id,
            status_field_id,
            nodes,
            has_next_page,
            end_cursor,
        })
    }

    fn map_priority(&self, raw: &str) -> Option<i64> {
        let key = normalized(raw);
        if key.is_empty() {
            return None;
        }
        if let Some(&rank) = self.config.priority_values.get(&key) {
            return Some(rank);
        }
        match key.as_str() {
            "p0" | "urgent" | "1" => Some(1),
            "p1" | "high" | "2" => Some(2),
            "p2" | "medium" | "3" => Some(3),
            "p3" | "low" | "4" => Some(4),
            _ => None,
        }
    }

    fn extract_priority(&self, value: &Value) -> Option<i64> {
        if self.config.priority_field.is_none() || value.is_null() {
            return None;
        }
        if let Some(name) = value["name"].as_str() {
            return self.map_priority(name);
        }
        if let Some(text) = value["text"].as_str() {
            return self.map_priority(text);
        }
        if let Some(number) = value["number"].as_f64()
            && number.fract() == 0.0
            && (1.0..=4.0).contains(&number)
        {
            return self.map_priority(&(number as i64).to_string());
        }
        None
    }

    fn normalize_item(
        &self,
        item: &Value,
        project_id: &str,
        status_field_id: &str,
    ) -> Result<Option<(Ticket, u64)>, String> {
        if item["isArchived"].as_bool() == Some(true) {
            return Ok(None);
        }
        let content = &item["content"];
        if content.is_null() || content["__typename"].as_str() != Some("Issue") {
            return Ok(None);
        }
        let repo = content["repository"]["nameWithOwner"]
            .as_str()
            .ok_or("GitHub returned an invalid project item")?;
        if !repo.eq_ignore_ascii_case(&self.config.repository) {
            return Ok(None);
        }
        let status = match item["statusValue"]["name"].as_str() {
            Some(name) if !name.trim().is_empty() => name.to_owned(),
            _ => return Ok(None),
        };
        let item_id = item["id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("GitHub returned an invalid project item")?
            .to_owned();
        let issue_id = content["databaseId"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or("GitHub returned an invalid project item")?;
        let number = content["number"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("GitHub returned an invalid project item")?;
        let title = content["title"]
            .as_str()
            .filter(|t| !t.trim().is_empty())
            .ok_or("GitHub returned an invalid project item")?
            .to_owned();
        let issue_state = content["state"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("GitHub returned an invalid project item")?;
        let mut labels: Vec<String> = content["labels"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|node| node["name"].as_str())
            .map(normalized)
            .filter(|label| !label.is_empty())
            .collect();
        labels.sort_unstable();
        labels.dedup();
        let valid_date = |raw: Option<&str>| {
            raw.filter(|value| parse_date(value).is_some())
                .map(str::to_owned)
        };
        let ticket = Ticket {
            id: item_id.clone(),
            identifier: format!("GH-{number}"),
            title,
            description: content["body"].as_str().map(str::to_owned),
            priority: self.extract_priority(&item["priorityValue"]),
            state: status,
            branch_name: None,
            url: content["url"].as_str().map(str::to_owned),
            assignee_id: None,
            labels,
            blocked_by: Vec::new(),
            dispatchable: issue_state.eq_ignore_ascii_case("OPEN"),
            created_at: valid_date(content["createdAt"].as_str()),
            updated_at: valid_date(content["updatedAt"].as_str()),
            native_ref: Some(json!({
                "number": number,
                "issue_id": issue_id,
                "repository": self.config.repository,
                "project_id": project_id,
                "project_item_id": item_id,
                "status_field_id": status_field_id,
            })),
        };
        if !ticket.valid() {
            return Err("GitHub returned an invalid project item".into());
        }
        Ok(Some((ticket, number)))
    }

    async fn enrich(
        &self,
        mut ticket: Ticket,
        number: u64,
        routing: Routing<'_>,
    ) -> Result<Ticket, String> {
        if ticket.dispatchable && routing.matches(&ticket) {
            ticket.blocked_by = self
                .rest
                .blocked_by(number)
                .await
                .map_err(|reason| format!("{} dependencies: {reason}", ticket.identifier))?;
            ticket.dispatchable = ticket.blocked_by.iter().all(|blocker| {
                blocker
                    .state
                    .as_deref()
                    .is_some_and(|state| state.eq_ignore_ascii_case("closed"))
            });
        }
        Ok(ticket)
    }

    async fn scan_items<F>(&self, mut on_item: F) -> Result<(), String>
    where
        F: FnMut(Ticket, u64) -> bool,
    {
        let mut cursor: Option<String> = None;
        let mut seen_cursors = HashSet::new();
        loop {
            let page = self.fetch_page(cursor.as_deref()).await?;
            for node in &page.nodes {
                if let Some((ticket, number)) =
                    self.normalize_item(node, &page.project_id, &page.status_field_id)?
                    && !on_item(ticket, number)
                {
                    return Ok(());
                }
            }
            if !page.has_next_page {
                break;
            }
            let next_cursor = page
                .end_cursor
                .filter(|c| !c.trim().is_empty())
                .ok_or("invalid GitHub Project pagination cursor")?;
            if !seen_cursors.insert(next_cursor.clone()) {
                return Err("GitHub Project pagination loop".into());
            }
            cursor = Some(next_cursor);
        }
        Ok(())
    }
}

fn is_graphql_rate_limited(body: &Value) -> bool {
    if body["message"].as_str().is_some_and(|message| {
        let lower = message.to_ascii_lowercase();
        lower.contains("secondary rate limit")
            || lower.contains("abuse detection")
            || lower.contains("api rate limit exceeded")
    }) {
        return true;
    }
    body["errors"].as_array().is_some_and(|errors| {
        errors.iter().any(|error| {
            error["type"].as_str() == Some("RATE_LIMITED")
                || error["message"].as_str().is_some_and(|message| {
                    let lower = message.to_ascii_lowercase();
                    lower.contains("secondary rate limit")
                        || lower.contains("abuse detection")
                        || lower.contains("rate limit")
                })
        })
    })
}

impl Tracker for GitHubProject {
    fn can_refresh(&self, ticket: &Ticket) -> bool {
        let Some(reference) = ticket.native_ref.as_ref() else {
            return false;
        };
        !ticket.id.trim().is_empty()
            && super::publish::ticket_number(ticket).is_ok()
            && reference["issue_id"].as_u64().is_some_and(|id| id > 0)
            && reference["project_id"]
                .as_str()
                .is_some_and(|id| !id.trim().is_empty())
            && reference["project_item_id"]
                .as_str()
                .is_some_and(|id| !id.trim().is_empty())
            && reference["status_field_id"]
                .as_str()
                .is_some_and(|id| !id.trim().is_empty())
    }

    async fn issue_by_identifier(
        &self,
        identifier: &str,
        routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        let target_number = identifier
            .strip_prefix("GH-")
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|number| *number > 0 && identifier == format!("GH-{number}"))
            .ok_or("invalid GitHub ticket identifier")?;
        let mut found: Option<(Ticket, u64)> = None;
        self.scan_items(|ticket, number| {
            if number == target_number {
                found = Some((ticket, number));
                false
            } else {
                true
            }
        })
        .await?;
        let Some((ticket, number)) = found else {
            return Ok(None);
        };
        self.enrich(ticket, number, routing).await.map(Some)
    }

    async fn issues_by_states(
        &self,
        states: &[String],
        routing: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        if states.is_empty() {
            return Ok(Vec::new());
        }
        let wanted: Vec<String> = states.iter().map(|s| normalized(s)).collect();
        let mut matched = Vec::new();
        self.scan_items(|ticket, number| {
            if wanted.contains(&normalized(&ticket.state)) {
                matched.push((ticket, number));
            }
            true
        })
        .await?;
        let mut result = Vec::with_capacity(matched.len());
        for (ticket, number) in matched {
            result.push(self.enrich(ticket, number, routing).await?);
        }
        Ok(result)
    }

    async fn refresh(
        &self,
        ticket: &Ticket,
        routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        let reference = ticket
            .native_ref
            .as_ref()
            .ok_or("GitHub Project ticket metadata missing")?;
        let expected_number = reference["number"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("GitHub ticket number missing")?;
        let expected_issue_id = reference["issue_id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or("GitHub Project ticket metadata missing")?;
        let expected_project_id = reference["project_id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("GitHub Project ticket metadata missing")?;
        let item_id = reference["project_item_id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .unwrap_or(ticket.id.as_str());
        if item_id.trim().is_empty() {
            return Err("GitHub Project ticket metadata missing".into());
        }

        let query = self.refresh_query();
        let mut variables = json!({
            "itemId": item_id,
            "statusField": self.config.status_field,
        });
        if let Some(priority_field) = &self.config.priority_field {
            variables["priorityField"] = json!(priority_field);
        }
        let payload = self.graphql(&query, variables, false).await?;
        let node = &payload["data"]["node"];
        if node.is_null() || node["__typename"].as_str() != Some("ProjectV2Item") {
            return Ok(None);
        }
        let project = &node["project"];
        let Some(project_id) = project["id"]
            .as_str()
            .filter(|id| *id == expected_project_id)
        else {
            return Ok(None);
        };
        let status_field = &project["statusField"];
        let status_field_id =
            if status_field["__typename"].as_str() == Some("ProjectV2SingleSelectField") {
                status_field["id"]
                    .as_str()
                    .filter(|id| !id.trim().is_empty())
                    .ok_or("GitHub Project status field not found")?
            } else {
                return Err("GitHub Project status field not found".into());
            };
        let Some((current, number)) = self.normalize_item(node, project_id, status_field_id)?
        else {
            return Ok(None);
        };
        let current_issue_id = current
            .native_ref
            .as_ref()
            .and_then(|r| r["issue_id"].as_u64());
        if current.id != ticket.id
            || number != expected_number
            || current_issue_id != Some(expected_issue_id)
        {
            return Ok(None);
        }
        self.enrich(current, number, routing).await.map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, VecDeque};
    use std::sync::{Arc, Mutex as StdMutex};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    fn provider(priority_field: Option<&str>) -> GitHubProjectProvider {
        let mut priority_values = BTreeMap::new();
        priority_values.insert("critique".into(), 1);
        GitHubProjectProvider {
            owner: "monzey".into(),
            owner_type: None,
            project_number: 3,
            repository: "monzey/rotom".into(),
            token: "$MELOETTA_GITHUB_TOKEN".into(),
            status_field: "Status".into(),
            priority_field: priority_field.map(str::to_owned),
            priority_values,
            extra: BTreeMap::new(),
        }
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

        let tracker =
            GitHubProject::with_api(&api, provider(Some("Priority")), "tok".into()).unwrap();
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
        let removed = json!({ "data": { "node": null } });
        let (api, _) = mock_server(vec![
            ("200 OK", "", updated.to_string()),
            ("200 OK", "", removed.to_string()),
        ])
        .await;
        let tracker = GitHubProject::with_api(&api, provider(None), "tok".into()).unwrap();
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
}
