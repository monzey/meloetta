use crate::{
    adapters::github::publish::{
        FEEDBACK_TOOL, HANDOFF_TOOL, PublicationSession, Publisher, TOOL_NAME,
    },
    agent::{Run, SessionEvent},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs::Permissions, io, os::unix::fs::PermissionsExt, path::Path, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::mpsc,
    time::timeout,
};

const MAX_REQUEST: u64 = 128 * 1024;
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    tool: String,
    arguments: Value,
}

pub(crate) struct Channel {
    listener: UnixListener,
    _directory: tempfile::TempDir,
}

impl Channel {
    pub(crate) fn open(agent_label: &str, review: bool) -> io::Result<(Self, String)> {
        let directory = tempfile::Builder::new()
            .prefix("mlt-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir()?;
        let socket = directory.path().canonicalize()?.join("rpc");
        let binary = std::env::current_exe()?;
        let command = format!(
            "{} agent-tool {}",
            shell_path(&binary)?,
            shell_path(&socket)?
        );
        let mut instructions = format!(
            "Use {agent_label}'s local command tool for Meloetta's GitHub operations in this attempt. \
             Use target alone to fetch refs/remotes/meloetta/<target> without publishing. Use source, target and commit with body for publication or pull_number for registration. Run this command with the workflow's JSON arguments:\n\n\
             {command} {TOOL_NAME} '<JSON object>'"
        );
        if review {
            instructions.push_str(&format!(
                "\n{command} {FEEDBACK_TOOL} '{{}}'\n\
                 {command} {HANDOFF_TOOL} '<JSON object>'"
            ));
        }
        instructions.push_str(
            "\n\nReplace each placeholder with a shell-quoted JSON object. \
             Read the JSON reply. Check success, then use text as the result or error.",
        );
        let listener = UnixListener::bind(socket)?;
        Ok((
            Self {
                listener,
                _directory: directory,
            },
            instructions,
        ))
    }

    pub(crate) async fn serve(
        &self,
        publisher: &Publisher,
        session: &mut PublicationSession,
        run: &Run,
        events: &mpsc::UnboundedSender<SessionEvent>,
    ) -> io::Result<()> {
        loop {
            let (mut connection, _) = self.listener.accept().await?;
            answer(&mut connection, publisher, session, run, events).await;
        }
    }
}

fn shell_path(path: &Path) -> io::Result<String> {
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "expected UTF-8 path"))?;
    Ok(format!("'{}'", path.replace('\'', "'\\''")))
}

pub(crate) async fn answer(
    connection: &mut (impl AsyncRead + AsyncWrite + Unpin),
    publisher: &Publisher,
    session: &mut PublicationSession,
    run: &Run,
    events: &mpsc::UnboundedSender<SessionEvent>,
) {
    let mut bytes = Vec::new();
    let received = timeout(
        FRAME_TIMEOUT,
        (&mut *connection)
            .take(MAX_REQUEST + 1)
            .read_to_end(&mut bytes),
    )
    .await;
    let request = match received {
        Ok(Ok(length)) if length as u64 <= MAX_REQUEST => {
            serde_json::from_slice::<Request>(&bytes).ok()
        }
        _ => None,
    };
    let result = match request {
        Some(request) if request.arguments.is_object() => {
            session
                .call(publisher, run, events, &request.tool, &request.arguments)
                .await
        }
        _ => Err("request: expected a tool name and JSON object within the size limit".into()),
    };
    let reply = match result {
        Ok(text) => json!({"success": true, "text": text}),
        Err(text) => json!({"success": false, "text": text}),
    };
    let bytes = reply.to_string();
    let _ = timeout(FRAME_TIMEOUT, connection.write_all(bytes.as_bytes())).await;
}

pub async fn request_publication(
    socket: &Path,
    tool: &str,
    arguments: &str,
) -> Result<String, String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|_| "request: expected valid JSON arguments")?;
    let request = json!({"tool": tool, "arguments": arguments}).to_string();
    if request.len() as u64 > MAX_REQUEST {
        return Err("request: arguments exceed the size limit".into());
    }
    async {
        let mut connection = UnixStream::connect(socket).await?;
        connection.write_all(request.as_bytes()).await?;
        connection.shutdown().await?;
        let mut reply = String::new();
        connection.read_to_string(&mut reply).await?;
        if reply.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "attempt ended without a reply",
            ));
        }
        Ok(reply)
    }
    .await
    .map_err(|error| format!("publication channel: {error}"))
}
