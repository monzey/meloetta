use crate::tracker::Ticket;
use serde_json::{Map, Value};
use std::path::PathBuf;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    HandedOff,
    ReviewReady,
    Transient(&'static str),
    Permanent(&'static str),
    Cancelled,
}

pub struct Run {
    pub key: u64,
    pub ticket: Ticket,
    pub cwd: PathBuf,
    pub prompt: String,
    pub max_turns: u64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TokenUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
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
    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static;
}
