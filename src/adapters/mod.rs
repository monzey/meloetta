pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod github;
pub mod grok;
pub mod ntfy;
pub mod publication;

pub(crate) use github::publish::source::refresh as refresh_workflow_source;

use crate::tracker::{Attachment, Routing, Ticket, Tracker};
use std::{
    env,
    ffi::CString,
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    process::Child,
    time::{Instant, timeout_at},
};

pub(crate) const HOST_ONLY_ENV: [&str; 2] =
    [github::publish::TOKEN_ENV, github::publish::HEAD_TOKEN_ENV];

pub enum WorkflowTracker {
    GitHub(Box<github::GitHub>),
    GitHubProject(Box<github::project::GitHubProject>),
}

impl Tracker for WorkflowTracker {
    fn can_refresh(&self, ticket: &Ticket) -> bool {
        match self {
            Self::GitHub(tracker) => tracker.can_refresh(ticket),
            Self::GitHubProject(tracker) => tracker.can_refresh(ticket),
        }
    }

    async fn issue_by_identifier(
        &self,
        identifier: &str,
        routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        match self {
            Self::GitHub(tracker) => tracker.issue_by_identifier(identifier, routing).await,
            Self::GitHubProject(tracker) => tracker.issue_by_identifier(identifier, routing).await,
        }
    }

    async fn issues_by_states(
        &self,
        states: &[String],
        routing: Routing<'_>,
    ) -> Result<Vec<Ticket>, String> {
        match self {
            Self::GitHub(tracker) => tracker.issues_by_states(states, routing).await,
            Self::GitHubProject(tracker) => tracker.issues_by_states(states, routing).await,
        }
    }

    async fn refresh(
        &self,
        ticket: &Ticket,
        routing: Routing<'_>,
    ) -> Result<Option<Ticket>, String> {
        match self {
            Self::GitHub(tracker) => tracker.refresh(ticket, routing).await,
            Self::GitHubProject(tracker) => tracker.refresh(ticket, routing).await,
        }
    }

    async fn materialize_attachments(
        &self,
        ticket: &Ticket,
        workspace: &Path,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Vec<Attachment> {
        match self {
            Self::GitHub(tracker) => {
                tracker
                    .materialize_attachments(ticket, workspace, cancelled)
                    .await
            }
            Self::GitHubProject(tracker) => {
                tracker
                    .materialize_attachments(ticket, workspace, cancelled)
                    .await
            }
        }
    }
}

pub(crate) fn resolve_executable(path: &Path) -> Option<PathBuf> {
    if path.is_absolute() {
        is_executable(path).then(|| path.to_path_buf())
    } else if path.file_name() == Some(path.as_os_str()) {
        env::var_os("PATH").and_then(|paths| {
            env::split_paths(&paths)
                .filter_map(|directory| std::path::absolute(directory.join(path)).ok())
                .find(|candidate| is_executable(candidate))
        })
    } else {
        None
    }
}

fn is_executable(path: &Path) -> bool {
    if !fs::metadata(path).is_ok_and(|entry| entry.is_file()) {
        return false;
    }
    CString::new(path.as_os_str().as_bytes()).is_ok_and(|path| unsafe {
        libc::faccessat(libc::AT_FDCWD, path.as_ptr(), libc::X_OK, libc::AT_EACCESS) == 0
    })
}

pub(crate) async fn terminate(child: &mut Child) -> io::Result<std::process::ExitStatus> {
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
