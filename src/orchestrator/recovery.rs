use super::{Cooldown, Resume, Retry, RetryContext, ReviewRecovery, ReviewWait};
use crate::{
    tracker::{Ticket, parse_date},
    workflow::{AgentKind, GitHubPublishSettings},
    workspace::Workspaces,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{self, BufReader, BufWriter, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use time::OffsetDateTime;
use tokio::time::Instant;

const VERSION: u32 = 1;

pub(super) fn path(root: &Path, workflow: Option<&Path>) -> PathBuf {
    let name = match workflow {
        Some(path) => {
            let hash = Sha256::digest(path.as_os_str().as_encoded_bytes());
            format!(".meloetta-recovery-{hash:x}.json")
        }
        None => ".meloetta-recovery.json".into(),
    };
    root.join(name)
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct SavedState {
    version: u32,
    pub retries: Value,
    pub quotas: Value,
}

impl SavedState {
    pub fn read(path: &Path) -> io::Result<Option<Self>> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if !file.metadata()?.is_file() {
            return Err(io::Error::other("recovery state is not a regular file"));
        }
        let state: Self = serde_json::from_reader(BufReader::new(file))?;
        if state.version != VERSION {
            return Err(io::Error::other("unsupported recovery state version"));
        }
        Ok(Some(state))
    }
}

pub(super) fn entries<T: DeserializeOwned>(
    records: Value,
    kind: &'static str,
) -> impl Iterator<Item = T> {
    let records = match records {
        Value::Array(records) => records,
        Value::Null => Vec::new(),
        _ => {
            tracing::warn!(
                event = "recovery_entry_ignored",
                kind,
                reason = "invalid_list"
            );
            Vec::new()
        }
    };
    records
        .into_iter()
        .enumerate()
        .filter_map(
            move |(index, record)| match serde_json::from_value(record) {
                Ok(record) => Some(record),
                Err(error) => {
                    tracing::warn!(
                        event = "recovery_entry_ignored",
                        kind,
                        index,
                        line = error.line(),
                        reason = "invalid_record"
                    );
                    None
                }
            },
        )
}

#[derive(Serialize)]
pub(super) struct State {
    pub retries: Vec<SavedRetry>,
    pub quotas: Vec<SavedQuota>,
}

impl State {
    pub fn write(&self, path: &Path) -> io::Result<()> {
        #[derive(Serialize)]
        struct Snapshot<'a> {
            version: u32,
            #[serde(flatten)]
            state: &'a State,
        }

        let root = path.parent().expect("recovery file in workspace root");
        let mut temporary = tempfile::NamedTempFile::new_in(root)?;
        let mut writer = BufWriter::new(temporary.as_file_mut());
        serde_json::to_writer(
            &mut writer,
            &Snapshot {
                version: VERSION,
                state: self,
            },
        )?;
        writer.flush()?;
        drop(writer);
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|error| error.error)?;
        File::open(root)?.sync_all()
    }
}

#[derive(Deserialize, Serialize)]
pub(super) struct SavedQuota {
    pub agent: AgentKind,
    pub due_at: String,
}

impl SavedQuota {
    pub fn restore(self, clock: &Clock) -> Result<Option<Cooldown>, &'static str> {
        if self.agent == AgentKind::Unknown {
            return Err("unknown_agent");
        }
        let due = clock.deadline(&self.due_at)?;
        Ok((due > Instant::now()).then_some(Cooldown {
            due,
            due_at: self.due_at,
        }))
    }
}

#[derive(Deserialize, Serialize)]
struct Identity {
    id: String,
    identifier: String,
    native_ref: Option<Value>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct SavedRetry {
    pub scope: String,
    ticket: Identity,
    workspace: PathBuf,
    attempt: u32,
    #[serde(default)]
    consecutive_failures: u64,
    due_at: String,
    reason: String,
    resume: Option<Resume>,
    next_agent: Option<AgentKind>,
    review: Option<ReviewWait>,
    review_recovery: Option<ReviewRecovery>,
    publication: Option<GitHubPublishSettings>,
}

impl SavedRetry {
    pub fn new(retry: &Retry, scope: &str, publication: Option<&GitHubPublishSettings>) -> Self {
        Self {
            scope: scope.into(),
            ticket: Identity {
                id: retry.ticket.id.clone(),
                identifier: retry.ticket.identifier.clone(),
                native_ref: retry.ticket.native_ref.clone(),
            },
            workspace: retry.context.workspaces.path(&retry.ticket),
            attempt: retry.attempt,
            consecutive_failures: retry.consecutive_failures,
            due_at: retry.due_at.clone(),
            reason: retry.reason.clone(),
            resume: retry.context.resume.clone(),
            next_agent: retry.next_agent,
            review: retry.review.clone(),
            review_recovery: retry.context.review_recovery.clone(),
            publication: publication.cloned(),
        }
    }

    pub fn issue_id(&self) -> &str {
        &self.ticket.id
    }

    pub fn restore(
        mut self,
        workspaces: &Workspaces,
        publication: Option<&GitHubPublishSettings>,
        clock: &Clock,
    ) -> Result<Retry, &'static str> {
        if self.ticket.id.trim().is_empty()
            || self.ticket.identifier.trim().is_empty()
            || self.reason.trim().is_empty()
        {
            return Err("missing_identity_or_reason");
        }
        if self.next_agent == Some(AgentKind::Unknown)
            || self.resume.as_ref().is_some_and(|resume| {
                resume.from == AgentKind::Unknown || resume.reason.trim().is_empty()
            })
        {
            return Err("invalid_agent_context");
        }
        let due = clock.deadline(&self.due_at)?;
        let ticket = Ticket {
            id: self.ticket.id,
            identifier: self.ticket.identifier,
            native_ref: self.ticket.native_ref,
            ..Ticket::default()
        };
        if self.workspace != workspaces.path(&ticket) {
            return Err("workspace_changed");
        }
        let review_context = self.review.is_some() || self.review_recovery.is_some();
        let publication_context = review_context
            || self
                .resume
                .as_ref()
                .is_some_and(|resume| resume.publication_only);
        if publication_context {
            let same_publication = match (self.publication.as_ref(), publication) {
                (Some(saved), Some(current)) => saved.same_review_target(current),
                (None, None) => true,
                _ => false,
            };
            let reason = if !same_publication
                || publication.is_none()
                || (review_context && publication.is_some_and(|settings| settings.review.is_none()))
            {
                Some("review_configuration_changed")
            } else if workspaces.verify_owner(&ticket).is_err() {
                Some("review_workspace_unavailable")
            } else {
                None
            };
            if let Some(reason) = reason {
                if self
                    .review
                    .as_ref()
                    .is_some_and(|review| review.after_handoff)
                {
                    return Err(reason);
                }
                self.review = None;
                self.review_recovery = None;
                self.reason = reason.into();
                if let Some(resume) = &mut self.resume {
                    resume.reason = reason.into();
                    resume.publication_only = false;
                }
                tracing::info!(event = "recovery_review_discarded", issue_id = %ticket.id, reason);
            }
        }
        Ok(Retry {
            ticket,
            context: RetryContext {
                workspaces: workspaces.clone(),
                resume: self.resume,
                review_recovery: self.review_recovery,
            },
            attempt: self.attempt,
            consecutive_failures: self.consecutive_failures,
            due,
            due_at: self.due_at,
            reason: self.reason,
            next_agent: self.next_agent,
            review: self.review,
        })
    }
}

pub(super) struct Clock {
    wall: OffsetDateTime,
    monotonic: Instant,
}

impl Clock {
    pub fn now() -> Self {
        Self {
            wall: OffsetDateTime::now_utc(),
            monotonic: Instant::now(),
        }
    }

    fn deadline(&self, due_at: &str) -> Result<Instant, &'static str> {
        let delay = parse_date(due_at).ok_or("invalid_deadline")? - self.wall;
        let offset = delay.unsigned_abs();
        if delay.is_negative() {
            self.monotonic.checked_sub(offset)
        } else {
            self.monotonic.checked_add(offset)
        }
        .ok_or("invalid_deadline")
    }
}
