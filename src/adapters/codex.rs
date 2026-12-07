use crate::{
    agent::{Agent, Outcome, Run, SessionEvent},
    workflow::CodexSettings,
};
use serde_json::{Value, json};
use std::{io, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{mpsc, oneshot, watch},
    time::{Instant, timeout, timeout_at},
};

pub struct Codex {
    settings: CodexSettings,
    tracker_secret: String,
}

struct Session {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Codex {
    pub fn new(settings: CodexSettings, tracker_secret: String) -> Self {
        Self {
            settings,
            tracker_secret,
        }
    }
}

impl Agent for Codex {
    fn run(
        &self,
        run: Run,
        mut stop: watch::Receiver<bool>,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> impl Future<Output = Outcome> + Send + 'static {
        let settings = self.settings.clone();
        let tracker_secret = self.tracker_secret.clone();
        async move {
            if *stop.borrow() {
                return Outcome::Cancelled;
            }
            if !run.cwd.is_absolute() || run.cwd.canonicalize().ok().as_ref() != Some(&run.cwd) {
                return Outcome::Permanent("invalid_session_directory");
            }
            let mut command = Command::new("bash");
            command
                .args(["--noprofile", "--norc", "-lc", &settings.command])
                .current_dir(&run.cwd)
                .env_clear()
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .process_group(0)
                .kill_on_drop(true);
            for name in [
                "PATH",
                "HOME",
                "USER",
                "LANG",
                "TERM",
                "CODEX_HOME",
                "OPENAI_API_KEY",
                "SSL_CERT_FILE",
                "SSL_CERT_DIR",
                "XDG_RUNTIME_DIR",
            ] {
                if name != tracker_secret
                    && let Some(value) = std::env::var_os(name)
                {
                    command.env(name, value);
                }
            }
            let Ok(mut child) = command.spawn() else {
                return Outcome::Permanent("agent_command_unavailable");
            };
            let mut stderr = child.stderr.take().expect("piped stderr");
            let drain =
                tokio::spawn(
                    async move { tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await },
                );
            let mut session = Session {
                input: child.stdin.take().expect("piped stdin"),
                output: BufReader::new(child.stdout.take().expect("piped stdout")),
            };
            let result = tokio::select! {
                biased;
                _ = stop.wait_for(|requested| *requested) => Outcome::Cancelled,
                result = session.execute(&settings, &run, &events) => {
                    result.map_or_else(|outcome| outcome, |()| Outcome::Completed)
                }
            };
            drop(session);
            let status = terminate(&mut child).await;
            drain.abort();
            if status.as_ref().ok().and_then(|status| status.code()) == Some(127) {
                Outcome::Permanent("agent_command_unavailable")
            } else {
                result
            }
        }
    }
}

async fn terminate(child: &mut Child) -> io::Result<std::process::ExitStatus> {
    if let Some(id) = child.id() {
        let group = -(id as libc::pid_t);
        // The child was launched in a new group so its descendants can be stopped together.
        unsafe {
            libc::kill(group, libc::SIGTERM);
        }
        let signal_deadline = Instant::now() + Duration::from_secs(5);
        let result = timeout_at(signal_deadline, child.wait()).await;
        loop {
            if unsafe { libc::kill(group, 0) } != 0 {
                break;
            }
            if Instant::now() >= signal_deadline {
                unsafe {
                    libc::kill(group, libc::SIGKILL);
                }
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        if let Ok(status) = result {
            return status;
        }
    }
    child.wait().await
}

impl Session {
    async fn send(&mut self, value: Value) -> Result<(), Outcome> {
        let mut bytes =
            serde_json::to_vec(&value).map_err(|_| Outcome::Permanent("agent_encoding_error"))?;
        bytes.push(b'\n');
        self.input
            .write_all(&bytes)
            .await
            .map_err(|_| Outcome::Transient("agent_input_closed"))
    }

    async fn receive(&mut self) -> Result<Value, Outcome> {
        use tokio::io::AsyncReadExt;
        const MAX_MESSAGE: u64 = 10 * 1024 * 1024;
        let mut line = Vec::new();
        if (&mut self.output)
            .take(MAX_MESSAGE + 1)
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| Outcome::Transient("agent_read_failed"))?
            == 0
        {
            return Err(Outcome::Transient("agent_output_closed"));
        }
        if line.len() as u64 > MAX_MESSAGE || line.last() != Some(&b'\n') {
            return Err(Outcome::Permanent("invalid_agent_frame"));
        }
        serde_json::from_slice(&line).map_err(|_| Outcome::Permanent("invalid_agent_json"))
    }

    async fn reject(&mut self, message: &Value) -> Result<bool, Outcome> {
        if let (Some(method), Some(id)) = (message["method"].as_str(), message.get("id")) {
            let reply = match method {
                "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
                    json!({"id": id, "result": {"decision": "decline"}})
                }
                _ => {
                    json!({"id": id, "error": {"code": -32601, "message": "Interactive requests are unavailable"}})
                }
            };
            self.send(reply).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn request(
        &mut self,
        id: Value,
        method: &str,
        params: Value,
        deadline: Duration,
    ) -> Result<Value, Outcome> {
        timeout(deadline, async {
            self.send(json!({"id": id, "method": method, "params": params}))
                .await?;
            loop {
                let message = self.receive().await?;
                if !self.reject(&message).await? && message.get("id") == Some(&id) {
                    return message
                        .get("result")
                        .cloned()
                        .ok_or(Outcome::Permanent("agent_request_rejected"));
                }
            }
        })
        .await
        .map_err(|_| Outcome::Transient("agent_request_timeout"))?
    }

    async fn execute(
        &mut self,
        settings: &CodexSettings,
        run: &Run,
        events: &mpsc::UnboundedSender<SessionEvent>,
    ) -> Result<(), Outcome> {
        let read = Duration::from_millis(settings.read_timeout_ms);
        let silence = Duration::from_millis(settings.turn_timeout_ms);
        self.request(
            json!(1),
            "initialize",
            json!({
                "clientInfo": {"name": "meloetta", "version": env!("CARGO_PKG_VERSION")}
            }),
            read,
        )
        .await?;
        timeout(read, self.send(json!({"method": "initialized"})))
            .await
            .map_err(|_| Outcome::Transient("agent_request_timeout"))??;
        let cwd = run
            .cwd
            .to_str()
            .ok_or(Outcome::Permanent("invalid_session_directory"))?;
        let thread = self.request(json!(2), "thread/start", json!({
            "cwd": cwd, "approvalPolicy": "never", "sandbox": "workspace-write", "ephemeral": true
        }), read).await?;
        let thread = thread["thread"]["id"]
            .as_str()
            .ok_or(Outcome::Permanent("agent_thread_missing"))?;
        for turn_number in 1..=run.max_turns {
            let prompt = if turn_number == 1 {
                &run.prompt
            } else {
                "Continue working on this issue from the current state."
            };
            let turn = self
                .request(
                    json!(format!("turn-{turn_number}")),
                    "turn/start",
                    json!({
                        "cwd": cwd,
                        "threadId": thread,
                        "approvalPolicy": "never",
                        "sandboxPolicy": {
                            "type": "workspaceWrite",
                            "writableRoots": [cwd],
                            "networkAccess": false,
                            "excludeSlashTmp": true,
                            "excludeTmpdirEnvVar": true
                        },
                        "input": [{"type": "text", "text": prompt, "text_elements": []}]
                    }),
                    read,
                )
                .await?;
            let turn = turn["turn"]["id"]
                .as_str()
                .ok_or(Outcome::Permanent("agent_turn_missing"))?;
            let _ = events.send(SessionEvent::Started {
                key: run.key,
                session_id: format!("{thread}-{turn}"),
            });
            self.wait_for_turn(thread, turn, silence).await?;
            let (reply, refreshed) = oneshot::channel();
            events
                .send(SessionEvent::TurnCompleted {
                    key: run.key,
                    reply,
                })
                .map_err(|_| Outcome::Cancelled)?;
            refreshed.await.map_err(|_| Outcome::Cancelled)??;
        }
        Ok(())
    }

    async fn wait_for_turn(
        &mut self,
        thread: &str,
        turn: &str,
        silence: Duration,
    ) -> Result<(), Outcome> {
        loop {
            let message = timeout(silence, async {
                let message = self.receive().await?;
                self.reject(&message).await?;
                Ok(message)
            })
            .await
            .map_err(|_| Outcome::Transient("agent_turn_timeout"))??;
            let params = &message["params"];
            if message["method"] == "turn/completed"
                && params["threadId"] == thread
                && params["turn"]["id"] == turn
            {
                let turn = &params["turn"];
                return match turn["status"].as_str() {
                    Some("completed") => Ok(()),
                    Some("interrupted") => Err(Outcome::Transient("agent_interrupted")),
                    Some("failed")
                        if matches!(
                            turn["error"]["codexErrorInfo"].as_str(),
                            Some(
                                "rateLimitExceeded"
                                    | "flexUnavailable"
                                    | "serverOverloaded"
                                    | "internalServerError"
                            )
                        ) =>
                    {
                        Err(Outcome::Transient("agent_temporarily_unavailable"))
                    }
                    _ => Err(Outcome::Permanent("agent_turn_failed")),
                };
            }
        }
    }
}
