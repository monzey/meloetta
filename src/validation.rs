use crate::{agent::Run, workflow::ValidationSettings, workspace::git_head};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{self, AsyncReadExt},
    process::Command,
    time::timeout,
};

pub(crate) const TOOL_NAME: &str = "validate_ticket";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request<'a> {
    commit: &'a str,
}

pub(crate) enum ValidationError {
    Request(&'static str),
    Failed,
    Blocked(String),
}

pub(crate) fn tool_spec() -> Value {
    json!({
        "type": "function",
        "name": TOOL_NAME,
        "description": "Run the required host-configured checks on the current commit.",
        "inputSchema": {
            "type": "object",
            "properties": {"commit": {"type": "string", "pattern": "^[0-9a-f]{40}$"}},
            "required": ["commit"],
            "additionalProperties": false
        }
    })
}

pub(crate) async fn validate(
    settings: &ValidationSettings,
    run: &Run,
    arguments: &Value,
) -> Result<String, ValidationError> {
    use ValidationError::{Blocked, Failed, Request as Reject};

    let request = Request::deserialize(arguments)
        .map_err(|_| Reject("request: expected only the commit SHA"))?;
    let commit = request.commit;
    if commit.len() != 40
        || !commit
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(Reject("request: expected a full commit SHA"));
    }
    let head = git_head(&run.cwd).await.map_err(Blocked)?;
    if head.trim() != commit {
        return Err(Reject(
            "workspace: requested commit is not the current HEAD",
        ));
    }

    let (program, args) = settings
        .command
        .split_first()
        .ok_or_else(|| Blocked("validation runner is missing".into()))?;
    let mut child = Command::new(program)
        .args(args)
        .arg(&run.cwd)
        .arg(commit)
        .current_dir("/")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| Blocked(format!("cannot start validation runner: {error}")))?;
    let group = ValidationGroup(child.id().expect("new validation child") as libc::pid_t);
    let mut stderr = child.stderr.take().expect("piped stderr");
    let mut diagnostic = Vec::new();
    let result = timeout(Duration::from_millis(settings.timeout_ms), async {
        tokio::try_join!(child.wait(), async {
            (&mut stderr).take(512).read_to_end(&mut diagnostic).await?;
            io::copy(&mut stderr, &mut io::sink()).await
        })
    })
    .await;
    drop(group);
    let (status, _) = result
        .map_err(|_| Blocked("validation runner timed out".into()))?
        .map_err(|error| Blocked(format!("cannot wait for validation runner: {error}")))?;
    let blocked = |reason: &str| {
        let detail = String::from_utf8_lossy(&diagnostic);
        let detail = detail.lines().find(|line| !line.trim().is_empty());
        Blocked(match detail {
            Some(line) => format!("{reason}. {}", line.trim().escape_debug()),
            None => reason.into(),
        })
    };
    match status.code() {
        Some(0) => {
            tracing::info!(event = "validation_succeeded", issue_id = %run.ticket.id,
                issue_identifier = %run.ticket.identifier, commit, command = ?settings.command);
            Ok(commit.into())
        }
        Some(1) => {
            tracing::warn!(event = "validation_failed", issue_id = %run.ticket.id,
                issue_identifier = %run.ticket.identifier, commit, command = ?settings.command,
                reason = "required checks failed (exit 1)");
            Err(Failed)
        }
        Some(124) => Err(blocked(
            "cannot start isolated validation sandbox (exit 124)",
        )),
        Some(125) => Err(blocked(
            "validation toolchain or checkout setup failed (exit 125)",
        )),
        Some(126) => Err(blocked("TCP loopback probe blocked (exit 126)")),
        _ => Err(blocked(&format!(
            "validation runner could not complete checks ({status})"
        ))),
    }
}

struct ValidationGroup(libc::pid_t);

impl Drop for ValidationGroup {
    fn drop(&mut self) {
        // The launcher owns a separate process group, including on tool cancellation.
        unsafe { libc::kill(-self.0, libc::SIGKILL) };
    }
}
