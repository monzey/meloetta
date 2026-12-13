use crate::{
    agent::{SecretRedactor, sanitize_summary},
    tracker::Ticket,
    workflow::NotificationKind,
};
use std::{
    collections::HashSet,
    future::Future,
    pin::Pin,
    sync::Arc,
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};

pub const DEFAULT_NOTIFICATION_CAPACITY: usize = 32;
const DEFAULT_NOTIFICATION_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_NOTIFICATION_REASON_CHARS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationEvent {
    pub kind: NotificationKind,
    pub issue_id: Option<String>,
    pub issue_identifier: Option<String>,
    pub issue_title: Option<String>,
    pub issue_url: Option<String>,
    pub pull_url: Option<String>,
    pub commit: Option<String>,
    pub run_url: Option<String>,
    pub reason: Option<String>,
    pub due_at: Option<String>,
}

impl NotificationEvent {
    pub fn for_ticket(kind: NotificationKind, ticket: &Ticket) -> Self {
        Self {
            kind,
            issue_id: Some(ticket.id.clone()),
            issue_identifier: Some(ticket.identifier.clone()),
            issue_title: Some(ticket.title.clone()),
            issue_url: ticket.url.clone(),
            pull_url: None,
            commit: None,
            run_url: None,
            reason: None,
            due_at: None,
        }
    }

    pub fn quota_wait(due_at: String) -> Self {
        Self {
            kind: NotificationKind::QuotaWait,
            issue_id: None,
            issue_identifier: None,
            issue_title: None,
            issue_url: None,
            pull_url: None,
            commit: None,
            run_url: None,
            reason: None,
            due_at: Some(due_at),
        }
    }
}

pub trait Notifier: Send + Sync + 'static {
    fn subscribes(&self, _kind: NotificationKind) -> bool {
        true
    }

    fn timeout(&self) -> Duration {
        DEFAULT_NOTIFICATION_TIMEOUT
    }

    fn notify(
        &self,
        event: NotificationEvent,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>>;
}

struct NotificationJob {
    notifier: Arc<dyn Notifier>,
    event: NotificationEvent,
    timeout: Duration,
    secrets: SecretRedactor,
    _permit: OwnedSemaphorePermit,
}

#[derive(Default)]
struct NotificationDedup {
    delivered_commits: HashSet<(NotificationKind, String, Option<String>)>,
    last_quota_due_at: Option<String>,
}

impl NotificationDedup {
    fn is_duplicate(&self, event: &NotificationEvent) -> bool {
        match event.kind {
            NotificationKind::PrPublished | NotificationKind::ReviewReady => {
                let issue_id = event.issue_id.clone().unwrap_or_default();
                self.delivered_commits
                    .contains(&(event.kind, issue_id, event.commit.clone()))
            }
            NotificationKind::QuotaWait => {
                event.due_at.is_some() && self.last_quota_due_at == event.due_at
            }
            NotificationKind::CiFailed | NotificationKind::AttemptFailed => false,
        }
    }

    fn record(&mut self, event: &NotificationEvent) {
        match event.kind {
            NotificationKind::PrPublished | NotificationKind::ReviewReady => {
                let issue_id = event.issue_id.clone().unwrap_or_default();
                self.delivered_commits
                    .insert((event.kind, issue_id, event.commit.clone()));
            }
            NotificationKind::QuotaWait => {
                if let Some(due_at) = &event.due_at {
                    self.last_quota_due_at = Some(due_at.clone());
                }
            }
            NotificationKind::CiFailed | NotificationKind::AttemptFailed => {}
        }
    }

    fn clear(&mut self) {
        self.delivered_commits.clear();
        self.last_quota_due_at = None;
    }
}

pub(crate) struct NotificationQueue {
    permits: Arc<Semaphore>,
    sender: Option<mpsc::UnboundedSender<NotificationJob>>,
    dedup: NotificationDedup,
}

impl Default for NotificationQueue {
    fn default() -> Self {
        Self::new(DEFAULT_NOTIFICATION_CAPACITY)
    }
}

impl NotificationQueue {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(capacity.max(1))),
            sender: None,
            dedup: NotificationDedup::default(),
        }
    }

    pub(crate) fn set_capacity(&mut self, capacity: usize) {
        self.permits = Arc::new(Semaphore::new(capacity.max(1)));
        self.sender = None;
    }

    pub(crate) fn clear_dedup(&mut self) {
        self.dedup.clear();
    }

    pub(crate) fn enqueue(
        &mut self,
        notifier: &Arc<dyn Notifier>,
        event: NotificationEvent,
        secrets: SecretRedactor,
    ) -> bool {
        if !notifier.subscribes(event.kind) {
            return false;
        }
        if self.dedup.is_duplicate(&event) {
            return false;
        }
        let Ok(permit) = self.permits.clone().try_acquire_owned() else {
            tracing::warn!(
                event = "notification_dropped",
                kind = event.kind.as_str(),
                reason = "notification_queue_full",
                issue_id = event.issue_id.as_deref(),
                issue_identifier = event.issue_identifier.as_deref(),
            );
            return false;
        };
        let sender = match self.sender.as_ref() {
            Some(sender) if !sender.is_closed() => sender,
            _ => {
                let Ok(handle) = tokio::runtime::Handle::try_current() else {
                    drop(permit);
                    return false;
                };
                let (sender, receiver) = mpsc::unbounded_channel();
                handle.spawn(run_worker(receiver));
                self.sender.insert(sender)
            }
        };
        let job = NotificationJob {
            notifier: notifier.clone(),
            timeout: notifier.timeout(),
            event: event.clone(),
            secrets,
            _permit: permit,
        };
        if sender.send(job).is_err() {
            tracing::warn!(
                event = "notification_dropped",
                kind = event.kind.as_str(),
                reason = "notification_worker_unavailable",
                issue_id = event.issue_id.as_deref(),
                issue_identifier = event.issue_identifier.as_deref(),
            );
            return false;
        }
        self.dedup.record(&event);
        true
    }
}

async fn run_worker(mut receiver: mpsc::UnboundedReceiver<NotificationJob>) {
    while let Some(job) = receiver.recv().await {
        let result = tokio::time::timeout(job.timeout, job.notifier.notify(job.event.clone())).await;
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                let redacted = job.secrets.redact(&error);
                let reason = sanitize_summary(&redacted, MAX_NOTIFICATION_REASON_CHARS)
                    .unwrap_or_else(|| "notification delivery failed".into());
                tracing::warn!(
                    event = "notification_failed",
                    kind = job.event.kind.as_str(),
                    issue_id = job.event.issue_id.as_deref(),
                    issue_identifier = job.event.issue_identifier.as_deref(),
                    %reason,
                );
            }
            Err(_) => {
                tracing::warn!(
                    event = "notification_failed",
                    kind = job.event.kind.as_str(),
                    issue_id = job.event.issue_id.as_deref(),
                    issue_identifier = job.event.issue_identifier.as_deref(),
                    reason = "notification_timeout",
                );
            }
        }
    }
}
