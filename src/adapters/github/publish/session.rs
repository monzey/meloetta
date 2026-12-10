use super::{FEEDBACK_TOOL, HANDOFF_TOOL, Publisher, TOOL_NAME};
use crate::agent::{Outcome, Run, SessionEvent};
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
        let observe = |observation| {
            let _ = events.send(SessionEvent::ReviewObserved { key, observation });
        };
        let track = |target| {
            let _ = events.send(SessionEvent::TrackReview { key, target });
        };
        match tool {
            TOOL_NAME => {
                self.publication_requested = true;
                let target = publisher.publish(&run.ticket, &run.cwd, args).await?;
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
            FEEDBACK_TOOL if publisher.review_enabled() => {
                let result = publisher.feedback(&run.ticket, args, observe).await;
                if result.is_err() {
                    self.review_retry.get_or_insert("review_feedback_failed");
                } else if self.review_retry == Some("review_feedback_failed") {
                    self.review_retry = None;
                }
                result
            }
            HANDOFF_TOOL if publisher.review_enabled() => {
                self.publication_requested = true;
                let (ready, acknowledged) = oneshot::channel();
                events
                    .send(SessionEvent::HandoffStarted { key, ready })
                    .map_err(|_| "request: inactive attempt")?;
                acknowledged
                    .await
                    .map_err(|_| "request: inactive attempt")?;
                let result = publisher
                    .handoff(&run.ticket, &run.cwd, args, track, observe)
                    .await;
                if result.is_ok() {
                    self.handed_off = Some(Outcome::ReviewReady);
                } else {
                    self.review_retry = Some("review_handoff_pending");
                    let _ = events.send(SessionEvent::HandoffFailed { key });
                }
                result
            }
            _ => Err("request: tool unavailable for this workflow".into()),
        }
    }
}
