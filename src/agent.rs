use crate::tracker::Ticket;
use crate::workflow::AgentKind;
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    LocalHandoff,
    PublicationPending,
    HandedOff,
    ReviewReady,
    Transient(&'static str),
    Permanent(&'static str),
    QuotaExhausted(Option<OffsetDateTime>),
    Cancelled,
}

pub struct Run {
    pub key: u64,
    pub agent_kind: AgentKind,
    pub ticket: Ticket,
    pub cwd: PathBuf,
    pub prompt: String,
    pub max_turns: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

impl TokenUsage {
    /// Retain the highest absolute reading for each counter and return its increase.
    pub(crate) fn update(&mut self, usage: &Self) -> Self {
        fn increase(previous: &mut Option<u64>, next: Option<u64>) -> Option<u64> {
            let next = next?;
            let current = previous.unwrap_or_default();
            *previous = Some(current.max(next));
            Some(next.saturating_sub(current))
        }

        Self {
            input_tokens: increase(&mut self.input_tokens, usage.input_tokens),
            output_tokens: increase(&mut self.output_tokens, usage.output_tokens),
            total_tokens: increase(&mut self.total_tokens, usage.total_tokens),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.input_tokens.is_none() && self.output_tokens.is_none() && self.total_tokens.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CiStatus {
    Unknown,
    Pending,
    Success,
    Failed,
}

#[derive(Debug)]
pub struct CiObservation {
    pub status: CiStatus,
    pub observed_at: OffsetDateTime,
    pub run_url: Option<String>,
}

pub struct ReviewObservation {
    pub pull_url: String,
    pub commit: String,
    pub awaiting_review: bool,
    pub ci: Option<CiObservation>,
}

#[derive(Clone, Debug)]
pub struct ReviewTarget {
    pub number: u64,
    pub pull_url: String,
    pub commit: String,
}

impl ReviewTarget {
    pub fn observation(
        &self,
        awaiting_review: bool,
        ci: Option<CiObservation>,
    ) -> ReviewObservation {
        ReviewObservation {
            pull_url: self.pull_url.clone(),
            commit: self.commit.clone(),
            awaiting_review,
            ci,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewOutcome {
    Waiting,
    Ready,
    Failed,
    Changed,
    Withdrawn,
    Blocked,
    Unavailable,
}

pub struct ReviewCheck {
    pub ci: Option<CiObservation>,
    pub outcome: ReviewOutcome,
}

pub enum SessionEvent {
    Activity {
        key: u64,
    },
    Started {
        key: u64,
        session_id: String,
    },
    Metrics {
        key: u64,
        usage: TokenUsage,
        rate_limits: Option<Map<String, Value>>,
    },
    HandoffStarted {
        key: u64,
        ready: oneshot::Sender<()>,
    },
    HandoffFailed {
        key: u64,
    },
    TrackReview {
        key: u64,
        target: ReviewTarget,
    },
    ReviewObserved {
        key: u64,
        observation: ReviewObservation,
    },
    TurnCompleted {
        key: u64,
        reply: oneshot::Sender<Result<(), Outcome>>,
    },
    Finished {
        key: u64,
        outcome: Outcome,
        finished_at: Instant,
    },
}

pub trait Agent {
    fn supports_publication(&self, _kind: AgentKind) -> bool {
        false
    }

    fn follow_review(
        &self,
        _ticket: &Ticket,
        _cwd: &Path,
        _target: &ReviewTarget,
    ) -> impl Future<Output = Option<ReviewCheck>> + Send {
        async { None }
    }

    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static;
}
