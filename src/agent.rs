use crate::tracker::Ticket;
use std::path::PathBuf;
use tokio::sync::{mpsc, oneshot, watch};

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    HandedOff,
    Transient(&'static str),
    Permanent(&'static str),
    ValidationBlocked {
        command: Vec<String>,
        reason: String,
    },
    Cancelled,
}

pub struct Run {
    pub key: u64,
    pub ticket: Ticket,
    pub cwd: PathBuf,
    pub prompt: String,
    pub max_turns: u64,
}

pub enum SessionEvent {
    Started {
        key: u64,
        session_id: String,
    },
    TurnCompleted {
        key: u64,
        reply: oneshot::Sender<Result<(), Outcome>>,
    },
    Finished {
        key: u64,
        outcome: Outcome,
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
