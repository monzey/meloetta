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
    // A remote handoff is already effective. A local verdict is provisional until
    // the agent finishes successfully.
    pub(crate) fn take_outcome(&mut self, succeeded: bool) -> Option<Outcome> {
        self.handed_off
            .take()
            .filter(|o| succeeded || !matches!(o, Outcome::Reviewed { .. }))
    }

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
        if let Some(target) = &run.review_target {
            match tool {
                FEEDBACK_TOOL => {}
                HANDOFF_TOOL => {
                    #[derive(serde::Deserialize)]
                    #[serde(deny_unknown_fields)]
                    struct Decision {
                        commit: String,
                        verdict: crate::agent::Verdict,
                        observations: String,
                    }
                    let decision: Decision = serde_json::from_value(args.clone())
                        .map_err(|_| "expected commit, verdict and observations")?;
                    if decision.commit != target.commit
                        || decision.observations.trim().is_empty()
                        || decision.observations.len() > 8192
                    {
                        return Err("expected reviewed SHA and 1–8192 bytes of observations".into());
                    }
                    self.handed_off = Some(Outcome::Reviewed {
                        verdict: decision.verdict,
                        observations: decision.observations,
                    });
                    return Ok("Review recorded for verification".into());
                }
                _ => return Err("reviewers cannot publish".into()),
            }
        }
        match tool {
            TOOL_NAME
                if args
                    .as_object()
                    .is_some_and(|o| o.len() == 1 && o.contains_key("target")) =>
            {
                emit_tool(ActivityStatus::Running);
                let result = publisher.prepare_target(&run.ticket, &run.cwd, args).await;
                emit_tool(if result.is_ok() {
                    ActivityStatus::Completed
                } else {
                    ActivityStatus::Failed
                });
                result
            }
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
                let result = publisher
                    .feedback_in(&run.ticket, args, observe, Some(&run.cwd))
                    .await;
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
