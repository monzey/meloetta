use std::path::PathBuf;
use tokio::sync::{mpsc, watch};

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Transient(&'static str),
    Permanent(&'static str),
    Cancelled,
}

pub struct Run {
    pub key: u64,
    pub cwd: PathBuf,
    pub prompt: String,
}

pub enum SessionEvent {
    Started { key: u64, session_id: String },
    Finished { key: u64, outcome: Outcome },
}

pub trait Agent {
    fn run(
        &self,
        run: Run,
        stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static;
}
