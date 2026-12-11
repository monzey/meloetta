use serde::Serialize;
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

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

pub trait Tracker {
    /// Validate the local identity needed to refresh a ticket restored from disk.
    fn can_refresh(&self, _ticket: &Ticket) -> bool {
        true
    }

    fn issues_by_states(
        &self,
        states: &[String],
    ) -> impl Future<Output = Result<Vec<Ticket>, String>> + Send;
    fn refresh(
        &self,
        ticket: &Ticket,
    ) -> impl Future<Output = Result<Option<Ticket>, String>> + Send;
}
