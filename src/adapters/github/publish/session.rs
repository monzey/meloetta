use super::{FEEDBACK_TOOL, HANDOFF_TOOL, Publisher, TOOL_NAME};
use crate::agent::{ActivityKind, ActivityStatus, ActivityStep, Outcome, Run, SessionEvent};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

#[derive(Default)]
pub(crate) struct PublicationSession {
    pub(crate) handed_off: Option<Outcome>,
    pub(crate) review_retry: Option<&'static str>,
    pub(crate) publication_requested: bool,
}

impl PublicationSession {
    pub(crate) async fn call(
        &mut self,
        publisher: &Publisher,
        run: &Run,
        events: &mpsc::UnboundedSender<SessionEvent>,
        tool: &str,
        args: &Value,
    ) -> Result<String, String> {
        if self.handed_off.is_some() {
            return Err("request: publication already handed off".into());
        }
        let key = run.key;
        let emit_tool = |status: ActivityStatus| {
            if let Some(step) = ActivityStep::new(ActivityKind::Tool, tool, Some(status)) {
                let _ = events.send(SessionEvent::activity_step(key, step));
            }
        };
        let observe = |observation| {
            let _ = events.send(SessionEvent::ReviewObserved { key, observation });
        };
        let track = |target| {
            let _ = events.send(SessionEvent::TrackReview { key, target });
        };
        match tool {
            TOOL_NAME => {
                emit_tool(ActivityStatus::Running);
                self.publication_requested = true;
                let result = publisher.publish(&run.ticket, &run.cwd, args).await;
                match result {
                    Ok(target) => {
                        emit_tool(ActivityStatus::Completed);
                        let url = target.pull_url.clone();
                        observe(target.observation(publisher.review_enabled(), None));
                        if publisher.review_enabled() {
                            track(target);
                            self.review_retry = Some("review_handoff_pending");
                        } else {
                            self.handed_off = Some(Outcome::HandedOff);
                        }
                        Ok(url)
                    }
                    Err(error) => {
                        emit_tool(ActivityStatus::Failed);
                        Err(error)
                    }
                }
            }
            FEEDBACK_TOOL if publisher.review_enabled() => {
                emit_tool(ActivityStatus::Running);
                let result = publisher.feedback(&run.ticket, args, observe).await;
                if result.is_err() {
                    emit_tool(ActivityStatus::Failed);
                    self.review_retry.get_or_insert("review_feedback_failed");
                } else {
                    emit_tool(ActivityStatus::Completed);
                    if self.review_retry == Some("review_feedback_failed") {
                        self.review_retry = None;
                    }
                }
                result
            }
            HANDOFF_TOOL if publisher.review_enabled() => {
                emit_tool(ActivityStatus::Running);
                self.publication_requested = true;
                let (ready, acknowledged) = oneshot::channel();
                if events
                    .send(SessionEvent::HandoffStarted { key, ready })
                    .is_err()
                    || acknowledged.await.is_err()
                {
                    emit_tool(ActivityStatus::Failed);
                    return Err("request: inactive attempt".into());
                }
                let result = publisher
                    .handoff(&run.ticket, &run.cwd, args, track, observe)
                    .await;
                if result.is_ok() {
                    emit_tool(ActivityStatus::Completed);
                    self.handed_off = Some(Outcome::ReviewReady);
                } else {
                    emit_tool(ActivityStatus::Failed);
                    self.review_retry = Some("review_handoff_pending");
                    let _ = events.send(SessionEvent::HandoffFailed { key });
                }
                result
            }
            _ => Err("request: tool unavailable for this workflow".into()),
        }
    }
}
