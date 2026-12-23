use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Attachment {
    pub path: String,
    pub alt: String,
    pub filename: String,
    pub status: String,
    pub media: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Ticket {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<i64>,
    pub state: String,
    pub branch_name: Option<String>,
    pub url: Option<String>,
    pub assignee_id: Option<String>,
    pub labels: Vec<String>,
    pub blocked_by: Vec<Blocker>,
    pub dispatchable: bool,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub native_ref: Option<Value>,
    pub attachments: Vec<Attachment>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Blocker {
    pub id: Option<String>,
    pub identifier: Option<String>,
    pub state: Option<String>,
}

impl Ticket {
    pub fn valid(&self) -> bool {
        [&self.id, &self.identifier, &self.title, &self.state]
            .iter()
            .all(|value| !value.trim().is_empty())
    }

    pub fn rank(&self) -> (i64, bool, Option<OffsetDateTime>, &str) {
        let priority = self.priority.filter(|n| (1..=4).contains(n)).unwrap_or(5);
        let date = self.created_at.as_deref().and_then(parse_date);
        (priority, date.is_none(), date, &self.identifier)
    }
}

pub fn parse_date(value: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value, &Rfc3339).ok()
}

pub fn normalized(value: &str) -> String {
    value.trim().to_lowercase()
}

#[derive(Clone, Copy)]
pub struct Routing<'a> {
    pub active_states: &'a [String],
    pub terminal_states: &'a [String],
    pub required_labels: &'a [String],
}

impl Routing<'_> {
    pub fn terminal(self, state: &str) -> bool {
        self.terminal_states.contains(&normalized(state))
    }

    pub fn matches(self, ticket: &Ticket) -> bool {
        let state = normalized(&ticket.state);
        self.active_states.contains(&state)
            && !self.terminal_states.contains(&state)
            && self
                .required_labels
                .iter()
                .all(|label| ticket.labels.contains(label))
    }
}

pub trait Tracker {
    /// Validate the local identity needed to refresh a ticket restored from disk.
    fn can_refresh(&self, _ticket: &Ticket) -> bool {
        true
    }

    fn issue_by_identifier(
        &self,
        _identifier: &str,
        _routing: Routing<'_>,
    ) -> impl Future<Output = Result<Option<Ticket>, String>> + Send {
        async { Ok(None) }
    }

    fn issues_by_states(
        &self,
        states: &[String],
        routing: Routing<'_>,
    ) -> impl Future<Output = Result<Vec<Ticket>, String>> + Send;
    fn refresh(
        &self,
        ticket: &Ticket,
        routing: Routing<'_>,
    ) -> impl Future<Output = Result<Option<Ticket>, String>> + Send;

    /// Download issue images after the workspace exists. Listing and refresh do not call it.
    fn materialize_attachments<'a>(
        &'a self,
        _ticket: &'a Ticket,
        _workspace: &'a Path,
        _cancelled: &'a (dyn Fn() -> bool + Sync),
    ) -> impl Future<Output = Vec<Attachment>> + Send + 'a {
        async { Vec::new() }
    }
}
