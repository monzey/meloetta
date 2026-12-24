use crate::{
    adapters::{HOST_ONLY_ENV, terminate},
    agent::{MAX_ACTIVITY_SUMMARY_CHARS, sanitize_summary},
    tracker::Ticket,
    workflow::HooksSettings,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fmt, fs,
    io::{self, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        io::AsRawFd,
        process::ExitStatusExt,
    },
    path::{Component, Path, PathBuf},
    pin::Pin,
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant as WallInstant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    sync::watch,
};

pub const MAX_GIT_COMMITS: usize = 20;
pub const MAX_GIT_FILES: usize = 50;
const GIT_OVERVIEW_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_GIT_OUTPUT_BYTES: usize = 2 * 1024 * 1024;
const MAX_HOOK_CAPTURE_BYTES: usize = 4096;
const MAX_HOOK_LOG_CHARS: usize = 512;
const HOOK_DRAIN_GRACE: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookKind {
    AfterCreate,
    BeforeRun,
    AfterRun,
    BeforeRemove,
}

impl HookKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AfterCreate => "after_create",
            Self::BeforeRun => "before_run",
            Self::AfterRun => "after_run",
            Self::BeforeRemove => "before_remove",
        }
    }

    fn is_fatal(self) -> bool {
        matches!(self, Self::AfterCreate | Self::BeforeRun)
    }
}

#[derive(Debug)]
struct HookError {
    hook: HookKind,
    reason: String,
}

impl fmt::Display for HookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} hook failed: {}", self.hook.as_str(), self.reason)
    }
}

impl std::error::Error for HookError {}

pub fn is_hook_error(error: &io::Error) -> bool {
    error.get_ref().is_some_and(|inner| inner.is::<HookError>())
}

pub(crate) const BASE_SYNC_FAILED: &str = "workspace_base_sync_failed";
pub(crate) const WORKSPACE_BASE_REF: &str = "refs/meloetta/workspace-base";

#[derive(Debug)]
struct BaseSyncError;

impl fmt::Display for BaseSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(BASE_SYNC_FAILED)
    }
}

impl std::error::Error for BaseSyncError {}

pub fn is_base_sync_error(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|inner| inner.is::<BaseSyncError>())
}

/// Populate the worktree and select its initial HEAD in a new, provisional clone.
pub trait WorkspaceBaseSync: Send + Sync {
    fn sync<'a>(
        &'a self,
        path: &'a Path,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;
}

#[derive(Clone)]
struct BaseSync(Arc<dyn WorkspaceBaseSync>);

impl PartialEq for BaseSync {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for BaseSync {}

#[derive(Clone, PartialEq, Eq)]
pub struct Workspaces {
    root: PathBuf,
    source: PathBuf,
    hooks: HooksSettings,
    removed_env: Vec<String>,
    base_sync: Option<BaseSync>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GitCommit {
    pub sha: String,
    pub subject: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GitFileChange {
    pub path: String,
    pub status: String,
    pub additions: Option<u64>,
    pub deletions: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GitOverview {
    pub branch: Option<String>,
    pub head_sha: String,
    pub head_short_sha: String,
    pub base_ref: Option<String>,
    pub commits_ahead: Vec<GitCommit>,
    pub commits_ahead_total: usize,
    pub files: Vec<GitFileChange>,
    pub files_total: usize,
    pub dirty: bool,
}

const OWNER: &str = ".git/meloetta-owner";
const LOCAL_HANDOFF: &str = ".git/meloetta-local-handoff";

fn failure(reason: &'static str) -> io::Error {
    io::Error::other(reason)
}

pub(crate) fn no_symlinks(path: &Path) -> io::Result<()> {
    for component in path.ancestors() {
        match fs::symlink_metadata(component) {
            Ok(attributes) if attributes.is_symlink() => {
                return Err(failure("symlink in workspace path"));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

pub(crate) enum ExcludeMeloetta {
    Ignored,
    GitMissing,
}

/// Keep `.meloetta/` out of `git status` and `git add` without a committed gitignore.
pub(crate) fn exclude_meloetta(workspace: &Path) -> io::Result<ExcludeMeloetta> {
    let git = workspace.join(".git");
    match fs::symlink_metadata(&git) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(ExcludeMeloetta::GitMissing);
        }
        Err(error) => return Err(error),
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(failure("symlink in workspace path"));
        }
        Ok(meta) if !meta.is_dir() => return Err(failure("invalid git directory")),
        Ok(_) => {}
    }
    let info = git.join("info");
    let exclude = info.join("exclude");
    no_symlinks(&git)?;
    no_symlinks(&info)?;
    no_symlinks(&exclude)?;
    if fs::symlink_metadata(&info).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err(failure("symlink in workspace path"));
    }
    if !info.exists() {
        fs::create_dir(&info)?;
    } else if !info.is_dir() {
        return Err(failure("invalid git exclude directory"));
    }
    no_symlinks(&info)?;
    no_symlinks(&exclude)?;
    let mut contents = if exclude.exists() {
        if fs::symlink_metadata(&exclude).is_ok_and(|meta| !meta.is_file()) {
            return Err(failure("invalid git exclude file"));
        }
        fs::read_to_string(&exclude)?
    } else {
        String::new()
    };
    if !contents.lines().any(|line| line.trim() == ".meloetta/") {
        if !contents.is_empty() && !contents.ends_with('\n') {
            contents.push('\n');
        }
        contents.push_str(".meloetta/\n");
        let temporary = info.join(".exclude-meloetta.tmp");
        if fs::symlink_metadata(&temporary).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(failure("symlink in workspace path"));
        }
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o644)
            .open(&temporary)?
            .write_all(contents.as_bytes())?;
        fs::rename(&temporary, &exclude)?;
    }
    Ok(ExcludeMeloetta::Ignored)
}

pub fn key(identifier: &str) -> String {
    let sanitized = identifier
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    if sanitized == identifier
        && !matches!(sanitized.as_str(), "" | "." | "..")
        && !sanitized.starts_with(".meloetta-")
        && sanitized.len() <= 200
    {
        return sanitized;
    }
    let hash = format!("{:x}", Sha256::digest(identifier.as_bytes()));
    format!(
        ".meloetta-key-{}-{}",
        sanitized.chars().take(180).collect::<String>(),
        &hash[..16]
    )
}

impl Workspaces {
    pub fn new(root: &Path, source: &Path) -> io::Result<Self> {
        let root = std::path::absolute(root)?;
        if root
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(failure("workspace root contains a parent component"));
        }
        no_symlinks(&root)?;
        let source = fs::canonicalize(source)?;
        if !root.is_absolute() || root.starts_with(&source) || source.starts_with(&root) {
            return Err(failure("workspace root overlaps source"));
        }
        let check = std::process::Command::new("git")
            .args(["rev-parse", "--verify", "HEAD^{commit}"])
            .current_dir(&source)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if !check.success() {
            return Err(failure("workspace source has no committed HEAD"));
        }
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)?;
        no_symlinks(&root)?;
        let root = fs::canonicalize(root)?;
        if fs::metadata(&root)?.permissions().mode() & 0o022 != 0 {
            return Err(failure("workspace root is writable by other users"));
        }
        Ok(Self {
            root,
            source,
            hooks: HooksSettings::default(),
            removed_env: Vec::new(),
            base_sync: None,
        })
    }

    pub fn with_base_sync(mut self, sync: Arc<dyn WorkspaceBaseSync>) -> Self {
        self.base_sync = Some(BaseSync(sync));
        self
    }

    pub(crate) fn with_base_sync_from(mut self, current: &Self) -> Self {
        self.base_sync.clone_from(&current.base_sync);
        self
    }

    pub fn with_hooks(mut self, hooks: HooksSettings) -> Self {
        self.hooks = hooks;
        self
    }

    pub fn with_removed_env(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        if !name.is_empty() && !self.removed_env.contains(&name) {
            self.removed_env.push(name);
        }
        self
    }

    pub fn with_removed_envs(mut self, names: impl IntoIterator<Item = String>) -> Self {
        for name in names {
            self = self.with_removed_env(name);
        }
        self
    }

    fn validate_workspace_dir(&self, path: &Path) -> io::Result<()> {
        if !path.is_absolute() || !path.starts_with(&self.root) || path == self.root {
            return Err(failure("workspace path is outside workspace root"));
        }
        no_symlinks(path)?;
        let canonical = fs::canonicalize(path)?;
        if canonical != path || !canonical.starts_with(&self.root) {
            return Err(failure("workspace path escaped workspace root"));
        }
        if !fs::symlink_metadata(path)?.is_dir() {
            return Err(failure("workspace path is not a directory"));
        }
        Ok(())
    }

    async fn run_hook(
        &self,
        hook: HookKind,
        ticket: &Ticket,
        cwd: &Path,
        script: &str,
        timeout: Duration,
        stop: Option<&mut watch::Receiver<bool>>,
    ) -> io::Result<()> {
        if script.trim().is_empty() {
            return Ok(());
        }
        if let Err(error) = self.validate_workspace_dir(cwd) {
            let reason = error.to_string();
            log_hook_failure(hook, ticket, cwd, None, None, 0, None, &reason);
            return Err(io::Error::other(HookError { hook, reason }));
        }
        if stop.as_ref().is_some_and(|signal| *signal.borrow()) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                format!("{} hook cancelled", hook.as_str()),
            ));
        }
        let timeout_ms = timeout.as_millis().min(u64::MAX as u128) as u64;
        let started = WallInstant::now();
        tracing::info!(
            event = "hook_started",
            hook = hook.as_str(),
            issue_id = %ticket.id,
            issue_identifier = %ticket.identifier,
            path = %cwd.display(),
            timeout_ms,
        );
        let mut command = Command::new("bash");
        command
            .args(["--noprofile", "--norc", "-lc", script])
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        for name in HOST_ONLY_ENV {
            command.env_remove(name);
        }
        for name in &self.removed_env {
            command.env_remove(name);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let duration_ms = started.elapsed().as_millis() as u64;
                let reason = format!("cannot spawn hook shell: {error}");
                log_hook_failure(hook, ticket, cwd, None, None, duration_ms, None, &reason);
                return Err(io::Error::other(HookError { hook, reason }));
            }
        };
        let stdout_task = tokio::spawn(drain_bounded(child.stdout.take().expect("piped stdout")));
        let stderr_task = tokio::spawn(drain_bounded(child.stderr.take().expect("piped stderr")));

        enum WaitOutcome {
            Exited(io::Result<std::process::ExitStatus>),
            TimedOut,
            Cancelled,
        }

        let outcome = match stop {
            Some(stop) => tokio::select! {
                biased;
                _ = async { let _ = stop.wait_for(|requested| *requested).await; } => WaitOutcome::Cancelled,
                result = tokio::time::timeout(timeout, child.wait()) => match result {
                    Ok(status) => WaitOutcome::Exited(status),
                    Err(_) => WaitOutcome::TimedOut,
                },
            },
            None => match tokio::time::timeout(timeout, child.wait()).await {
                Ok(status) => WaitOutcome::Exited(status),
                Err(_) => WaitOutcome::TimedOut,
            },
        };

        match outcome {
            WaitOutcome::TimedOut => {
                let _ = terminate(&mut child).await;
                let output = collect_hook_output(stdout_task, stderr_task).await;
                let duration_ms = started.elapsed().as_millis() as u64;
                log_hook_timeout(
                    hook,
                    ticket,
                    cwd,
                    timeout_ms,
                    duration_ms,
                    output.as_deref(),
                );
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    HookError {
                        hook,
                        reason: format!("timed out after {timeout_ms}ms"),
                    },
                ))
            }
            WaitOutcome::Cancelled => {
                let _ = terminate(&mut child).await;
                stdout_task.abort();
                stderr_task.abort();
                let duration_ms = started.elapsed().as_millis() as u64;
                tracing::info!(
                    event = "hook_cancelled",
                    hook = hook.as_str(),
                    issue_id = %ticket.id,
                    issue_identifier = %ticket.identifier,
                    path = %cwd.display(),
                    duration_ms,
                );
                Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    format!("{} hook cancelled", hook.as_str()),
                ))
            }
            WaitOutcome::Exited(Ok(status)) if status.success() => {
                let _ = collect_hook_output(stdout_task, stderr_task).await;
                let duration_ms = started.elapsed().as_millis() as u64;
                tracing::info!(
                    event = "hook_completed",
                    hook = hook.as_str(),
                    issue_id = %ticket.id,
                    issue_identifier = %ticket.identifier,
                    path = %cwd.display(),
                    duration_ms,
                );
                Ok(())
            }
            WaitOutcome::Exited(Ok(status)) => {
                let output = collect_hook_output(stdout_task, stderr_task).await;
                let duration_ms = started.elapsed().as_millis() as u64;
                let exit_code = status.code();
                let signal = status.signal();
                let reason = match (exit_code, signal) {
                    (Some(code), _) => format!("exit status {code}"),
                    (None, Some(sig)) => format!("terminated by signal {sig}"),
                    (None, None) => "non-zero exit status".into(),
                };
                log_hook_failure(
                    hook,
                    ticket,
                    cwd,
                    exit_code,
                    signal,
                    duration_ms,
                    output.as_deref(),
                    &reason,
                );
                Err(io::Error::other(HookError { hook, reason }))
            }
            WaitOutcome::Exited(Err(error)) => {
                let _ = terminate(&mut child).await;
                let output = collect_hook_output(stdout_task, stderr_task).await;
                let duration_ms = started.elapsed().as_millis() as u64;
                let reason = format!("cannot wait for hook: {error}");
                log_hook_failure(
                    hook,
                    ticket,
                    cwd,
                    None,
                    None,
                    duration_ms,
                    output.as_deref(),
                    &reason,
                );
                Err(io::Error::other(HookError { hook, reason }))
            }
        }
    }

    pub async fn run_before_run(
        &self,
        ticket: &Ticket,
        path: &Path,
        stop: &mut watch::Receiver<bool>,
    ) -> io::Result<()> {
        let Some(script) = self
            .hooks
            .before_run
            .as_deref()
            .filter(|script| !script.trim().is_empty())
        else {
            return Ok(());
        };
        if let Err(error) = self
            .validate_workspace_dir(path)
            .and_then(|()| self.ownership(path, ticket))
        {
            let reason = error.to_string();
            log_hook_failure(
                HookKind::BeforeRun,
                ticket,
                path,
                None,
                None,
                0,
                None,
                &reason,
            );
            return Err(io::Error::other(HookError {
                hook: HookKind::BeforeRun,
                reason,
            }));
        }
        self.run_hook(
            HookKind::BeforeRun,
            ticket,
            path,
            script,
            self.hooks.timeout(),
            Some(stop),
        )
        .await
    }

    pub async fn run_after_run(&self, ticket: &Ticket, path: &Path) {
        let Some(script) = self
            .hooks
            .after_run
            .as_deref()
            .filter(|script| !script.trim().is_empty())
        else {
            return;
        };
        if let Err(error) = self
            .validate_workspace_dir(path)
            .and_then(|()| self.ownership(path, ticket))
        {
            let reason = error.to_string();
            log_hook_failure(
                HookKind::AfterRun,
                ticket,
                path,
                None,
                None,
                0,
                None,
                &reason,
            );
            return;
        }
        let _ = self
            .run_hook(
                HookKind::AfterRun,
                ticket,
                path,
                script,
                self.hooks.timeout(),
                None,
            )
            .await;
    }

    pub(crate) fn source(&self) -> &Path {
        &self.source
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        let overlap = |a: &Path, b: &Path| a.starts_with(b) || b.starts_with(a);
        overlap(&self.root, &other.root)
            || overlap(&self.root, &other.source)
            || overlap(&self.source, &other.root)
    }

    pub(crate) fn same_location(&self, other: &Self) -> bool {
        self.root == other.root && self.source == other.source
    }

    pub fn path(&self, ticket: &Ticket) -> PathBuf {
        self.root.join(key(&ticket.identifier))
    }

    fn ownership(&self, path: &Path, ticket: &Ticket) -> io::Result<()> {
        no_symlinks(path)?;
        no_symlinks(&path.join(OWNER))?;
        let owner = fs::read_to_string(path.join(OWNER))?;
        if owner != ticket.id {
            return Err(failure("workspace owner mismatch"));
        }
        Ok(())
    }

    pub(crate) fn verify_owner(&self, ticket: &Ticket) -> io::Result<()> {
        self.ownership(&self.path(ticket), ticket)
    }

    pub(crate) fn locally_handed_off(&self, ticket: &Ticket) -> io::Result<bool> {
        let path = self.path(ticket);
        let marker = path.join(LOCAL_HANDOFF);
        match fs::symlink_metadata(marker) {
            Ok(entry) if entry.is_file() => {
                self.ownership(&path, ticket)?;
                Ok(true)
            }
            Ok(_) => Err(failure("invalid local handoff marker")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn mark_local_handoff(&self, ticket: &Ticket) -> io::Result<()> {
        let path = self.path(ticket);
        self.ownership(&path, ticket)?;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path.join(LOCAL_HANDOFF))?;
        Ok(())
    }

    pub fn clear_local_handoff(&self, ticket: &Ticket) -> io::Result<bool> {
        let path = self.path(ticket);
        no_symlinks(&path)?;
        let marker = path.join(LOCAL_HANDOFF);
        match fs::symlink_metadata(&marker) {
            Ok(entry) if entry.is_file() => {
                self.validate_workspace_dir(&path)?;
                self.ownership(&path, ticket)?;
                no_symlinks(&marker)?;
                match fs::remove_file(&marker) {
                    Ok(()) => Ok(true),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                    Err(error) => Err(error),
                }
            }
            Ok(_) => Err(failure("invalid local handoff marker")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub async fn prepare(
        &self,
        ticket: &Ticket,
        stop: &mut watch::Receiver<bool>,
    ) -> io::Result<PathBuf> {
        let path = self.path(ticket);
        if *stop.borrow() {
            return Err(failure("workspace preparation cancelled"));
        }
        no_symlinks(&path)?;
        if self
            .root
            .join(format!(".meloetta-cleanup-{}", key(&ticket.identifier)))
            .try_exists()?
        {
            return Err(failure("workspace cleanup is pending"));
        }
        if path.try_exists()? {
            self.ownership(&path, ticket)?;
            return Ok(path);
        }
        let staging = tempfile::Builder::new()
            .prefix(".meloetta-")
            .tempdir_in(&self.root)?;
        let mut clone = Command::new("git");
        clone.args(["clone", "--no-local"]);
        if self.base_sync.is_some() {
            clone
                .args(["--no-checkout", "--template="])
                .env_clear()
                .envs(std::env::var_os("PATH").map(|path| ("PATH", path)));
        }
        clone
            .arg("--")
            .arg(&self.source)
            .arg(staging.path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = clone.spawn()?;
        let status = tokio::select! {
            result = child.wait() => result?,
            _ = async { let _ = stop.wait_for(|requested| *requested).await; } => {
                let _ = child.kill().await;
                return Err(failure("workspace preparation cancelled"));
            }
        };
        if !status.success() {
            return Err(if status.signal().is_some() {
                io::Error::new(io::ErrorKind::Interrupted, "git clone interrupted")
            } else {
                failure("git clone failed")
            });
        }
        if let Some(sync) = &self.base_sync {
            let result = tokio::select! {
                biased;
                _ = async { let _ = stop.wait_for(|requested| *requested).await; } => {
                    return Err(failure("workspace preparation cancelled"));
                }
                result = sync.0.sync(staging.path()) => result,
            };
            if result.is_err() {
                tracing::warn!(
                    event = BASE_SYNC_FAILED,
                    issue_id = %ticket.id,
                    issue_identifier = %ticket.identifier,
                );
                return Err(io::Error::other(BaseSyncError));
            }
        }
        let head = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(staging.path())
            .kill_on_drop(true)
            .output()
            .await?;
        if !head.status.success() {
            return Err(failure("cannot identify cloned commit"));
        }
        let commit = String::from_utf8_lossy(&head.stdout).trim().to_owned();
        if *stop.borrow() {
            return Err(failure("workspace preparation cancelled"));
        }
        fs::rename(staging.path(), &path)?;
        if let Some(script) = self
            .hooks
            .after_create
            .as_deref()
            .filter(|script| !script.trim().is_empty())
            && let Err(error) = self
                .run_hook(
                    HookKind::AfterCreate,
                    ticket,
                    &path,
                    script,
                    self.hooks.timeout(),
                    Some(stop),
                )
                .await
        {
            self.remove_partial(&path);
            return Err(error);
        }
        if *stop.borrow() {
            self.remove_partial(&path);
            return Err(failure("workspace preparation cancelled"));
        }
        let write_owner = || -> io::Result<()> {
            no_symlinks(&path)?;
            no_symlinks(&path.join(OWNER))?;
            fs::write(path.join(OWNER), &ticket.id)
        };
        if let Err(error) = write_owner() {
            self.remove_partial(&path);
            return Err(error);
        }
        tracing::info!(event = "workspace_created", issue_id = %ticket.id, commit = %commit);
        Ok(path)
    }

    fn remove_partial(&self, path: &Path) {
        if no_symlinks(path).is_ok() && path.starts_with(&self.root) && path != self.root {
            let _ = fs::remove_dir_all(path);
        }
    }

    pub async fn cleanup(&self, ticket: &Ticket) -> io::Result<()> {
        let path = self.path(ticket);
        no_symlinks(&path)?;
        let staging = self
            .root
            .join(format!(".meloetta-cleanup-{}", key(&ticket.identifier)));
        let tree = staging.join("tree");
        let owner = staging.join("owner");
        no_symlinks(&tree)?;
        no_symlinks(&owner)?;
        if !staging.try_exists()? {
            if !path.try_exists()? {
                return Ok(());
            }
            self.ownership(&path, ticket)?;
            if let Some(script) = self
                .hooks
                .before_remove
                .as_deref()
                .filter(|script| !script.trim().is_empty())
            {
                let _ = self
                    .run_hook(
                        HookKind::BeforeRemove,
                        ticket,
                        &path,
                        script,
                        self.hooks.timeout(),
                        None,
                    )
                    .await;
            }
            no_symlinks(&path)?;
            if !path.try_exists()? {
                return Ok(());
            }
            fs::DirBuilder::new().mode(0o700).create(&staging)?;
            if let Err(error) =
                fs::write(&owner, &ticket.id).and_then(|()| fs::rename(&path, &tree))
            {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        }
        if fs::read_to_string(&owner)? != ticket.id || path.try_exists()? {
            return Err(failure("workspace cleanup owner mismatch"));
        }
        if tree.try_exists()? {
            fs::remove_dir_all(&tree)?;
        }
        fs::remove_dir_all(&staging)
    }

    pub async fn git_overview(
        &self,
        issue_id: &str,
        issue_identifier: &str,
    ) -> Option<GitOverview> {
        let workspace_key = key(issue_identifier);
        let path = self.root.join(&workspace_key);
        if no_symlinks(&path).is_err() {
            return None;
        }
        if self
            .root
            .join(format!(".meloetta-cleanup-{workspace_key}"))
            .try_exists()
            .unwrap_or(true)
        {
            return None;
        }
        if !path.try_exists().unwrap_or(false) {
            return None;
        }
        if !fs::symlink_metadata(path.join(".git")).is_ok_and(|meta| meta.is_dir()) {
            return None;
        }
        let owner_path = path.join(OWNER);
        if no_symlinks(&owner_path).is_err() {
            return None;
        }
        let owner = fs::read_to_string(&owner_path).ok()?;
        if owner != issue_id {
            return None;
        }
        let multi_thread = tokio::runtime::Handle::try_current().is_ok_and(|handle| {
            handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread
        });
        if multi_thread {
            tokio::task::spawn_blocking(move || read_git_overview_blocking(&path))
                .await
                .ok()
                .flatten()
        } else {
            read_git_overview_blocking(&path)
        }
    }
}

fn git_readonly(cwd: &Path) -> std::process::Command {
    let mut command = std::process::Command::new("git");
    command
        .current_dir(cwd)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args([
            "--no-replace-objects",
            "--git-dir=.git",
            "--work-tree=.",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
}

fn git_bytes_blocking(cwd: &Path, args: &[&str], deadline: WallInstant) -> Option<Vec<u8>> {
    if WallInstant::now() >= deadline {
        return None;
    }
    let mut child = git_readonly(cwd).args(args).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let fd = stdout.as_raw_fd();
    let mut data = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let Some(remaining) = deadline.checked_duration_since(WallInstant::now()) else {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        };
        let timeout_ms = remaining.as_millis().clamp(1, i32::MAX as u128) as i32;
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if ready < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        if ready == 0 {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        if pfd.revents & libc::POLLNVAL != 0 {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        match stdout.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if data.len().saturating_add(n) > MAX_GIT_OUTPUT_BYTES {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                data.extend_from_slice(&chunk[..n]);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    drop(stdout);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success().then_some(data),
            Ok(None) => {
                if WallInstant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn git_text_blocking(cwd: &Path, args: &[&str], deadline: WallInstant) -> Option<String> {
    let bytes = git_bytes_blocking(cwd, args, deadline)?;
    String::from_utf8(bytes).ok()
}

fn read_git_overview_blocking(cwd: &Path) -> Option<GitOverview> {
    let deadline = WallInstant::now() + GIT_OVERVIEW_TIMEOUT;
    let head_sha = git_text_blocking(cwd, &["rev-parse", "--verify", "HEAD^{commit}"], deadline)?
        .trim()
        .to_owned();
    if head_sha.len() != 40 || !head_sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let head_short_sha = git_text_blocking(cwd, &["rev-parse", "--short", "HEAD"], deadline)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| head_sha[..7].to_owned());
    let branch = git_text_blocking(
        cwd,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
        deadline,
    )
    .map(|s| s.trim().to_owned())
    .filter(|s| !s.is_empty());

    let base_ref = resolve_base_ref(cwd, deadline);
    let (commits_ahead, commits_ahead_total) = if let Some(base) = base_ref.as_deref() {
        let range = format!("{base}..HEAD");
        let total = git_text_blocking(cwd, &["rev-list", "--count", &range], deadline)
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let limit = MAX_GIT_COMMITS.to_string();
        let commits = if total > 0 {
            git_text_blocking(
                cwd,
                &["log", "-n", &limit, "--format=%h%x1f%s", &range],
                deadline,
            )
            .map(|raw| parse_commits(&raw))
            .unwrap_or_default()
        } else {
            Vec::new()
        };
        (commits, total)
    } else {
        (Vec::new(), 0)
    };

    let stats = git_bytes_blocking(
        cwd,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--numstat",
            "-z",
            "HEAD",
        ],
        deadline,
    )
    .map(|raw| parse_numstat(&raw))
    .unwrap_or_default();
    let status_bytes = git_bytes_blocking(
        cwd,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        deadline,
    )
    .unwrap_or_default();
    let mut files = parse_porcelain_status(&status_bytes, &stats);
    let files_total = files.len();
    let dirty = files_total > 0;
    files.truncate(MAX_GIT_FILES);

    Some(GitOverview {
        branch,
        head_sha,
        head_short_sha,
        base_ref,
        commits_ahead,
        commits_ahead_total,
        files,
        files_total,
        dirty,
    })
}

fn resolve_base_ref(cwd: &Path, deadline: WallInstant) -> Option<String> {
    if git_text_blocking(
        cwd,
        &[
            "rev-parse",
            "--verify",
            &format!("{WORKSPACE_BASE_REF}^{{commit}}"),
        ],
        deadline,
    )
    .is_some()
    {
        return Some(WORKSPACE_BASE_REF.into());
    }
    if let Some(origin_head) = git_text_blocking(
        cwd,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
        deadline,
    ) {
        let candidate = origin_head.trim();
        if !candidate.is_empty()
            && git_text_blocking(
                cwd,
                &["rev-parse", "--verify", &format!("{candidate}^{{commit}}")],
                deadline,
            )
            .is_some()
        {
            return Some(candidate.to_owned());
        }
    }
    if let Some(upstream) = git_text_blocking(
        cwd,
        &[
            "rev-parse",
            "--verify",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
        deadline,
    ) {
        let candidate = upstream.trim();
        if !candidate.is_empty()
            && git_text_blocking(
                cwd,
                &["rev-parse", "--verify", &format!("{candidate}^{{commit}}")],
                deadline,
            )
            .is_some()
        {
            return Some(candidate.to_owned());
        }
    }
    for fallback in ["origin/main", "origin/master"] {
        if git_text_blocking(
            cwd,
            &["rev-parse", "--verify", &format!("{fallback}^{{commit}}")],
            deadline,
        )
        .is_some()
        {
            return Some(fallback.into());
        }
    }
    None
}

fn parse_commits(raw: &str) -> Vec<GitCommit> {
    raw.lines()
        .filter_map(|line| {
            let (sha, subject) = line.split_once('\x1f')?;
            let sha = sha.trim();
            if sha.is_empty() {
                return None;
            }
            let subject = sanitize_summary(subject, MAX_ACTIVITY_SUMMARY_CHARS)
                .unwrap_or_else(|| "(sans titre)".into());
            Some(GitCommit {
                sha: sha.to_owned(),
                subject,
            })
        })
        .take(MAX_GIT_COMMITS)
        .collect()
}

fn parse_numstat(raw: &[u8]) -> HashMap<String, (Option<u64>, Option<u64>)> {
    let mut map = HashMap::new();
    let mut parts = raw.split(|&b| b == 0);
    while let Some(entry) = parts.next() {
        if entry.is_empty() {
            continue;
        }
        let Ok(text) = std::str::from_utf8(entry) else {
            continue;
        };
        let mut fields = text.splitn(3, '\t');
        let Some(add_raw) = fields.next() else {
            continue;
        };
        let Some(del_raw) = fields.next() else {
            continue;
        };
        let Some(path_field) = fields.next() else {
            continue;
        };
        let additions = add_raw.parse::<u64>().ok();
        let deletions = del_raw.parse::<u64>().ok();
        // When a rename happens with -z, path_field is empty and the next two NUL entries are old\0new.
        let path = if path_field.is_empty() {
            let _old = parts.next();
            let Some(new_bytes) = parts.next() else {
                continue;
            };
            match std::str::from_utf8(new_bytes) {
                Ok(p) => p,
                Err(_) => continue,
            }
        } else {
            path_field
        };
        if is_safe_relative_path(path) {
            map.insert(path.to_owned(), (additions, deletions));
        }
    }
    map
}

fn parse_porcelain_status(
    raw: &[u8],
    stats: &HashMap<String, (Option<u64>, Option<u64>)>,
) -> Vec<GitFileChange> {
    let mut files = Vec::new();
    let mut parts = raw.split(|&b| b == 0);
    while let Some(entry) = parts.next() {
        if entry.len() < 4 || entry[2] != b' ' {
            continue;
        }
        let x = entry[0] as char;
        let y = entry[1] as char;
        let Ok(path) = std::str::from_utf8(&entry[3..]) else {
            continue;
        };
        if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
            let _ = parts.next();
        }
        if !is_safe_relative_path(path) {
            continue;
        }
        let status = match (x, y) {
            ('?', '?') => "untracked",
            ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D') => "unmerged",
            ('R', _) | (_, 'R') => "renamed",
            ('C', _) | (_, 'C') => "copied",
            ('D', _) | (_, 'D') => "deleted",
            ('A', _) | (_, 'A') => "added",
            _ => "modified",
        };
        let (additions, deletions) = stats.get(path).copied().unwrap_or((None, None));
        files.push(GitFileChange {
            path: path.to_owned(),
            status: status.into(),
            additions,
            deletions,
        });
    }
    files
}

fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') {
        return false;
    }
    Path::new(path)
        .components()
        .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

async fn drain_bounded<R: AsyncRead + Unpin>(mut reader: R) -> (Vec<u8>, bool) {
    let mut captured = Vec::new();
    let mut truncated = false;
    let mut buffer = [0u8; 2048];
    loop {
        match reader.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let remaining = MAX_HOOK_CAPTURE_BYTES.saturating_sub(captured.len());
                if remaining > 0 {
                    let take = remaining.min(n);
                    captured.extend_from_slice(&buffer[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
        }
    }
    (captured, truncated)
}

async fn collect_stream(mut task: tokio::task::JoinHandle<(Vec<u8>, bool)>) -> (Vec<u8>, bool) {
    match tokio::time::timeout(HOOK_DRAIN_GRACE, &mut task).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => (Vec::new(), false),
        Err(_) => {
            task.abort();
            (Vec::new(), false)
        }
    }
}

async fn collect_hook_output(
    stdout_task: tokio::task::JoinHandle<(Vec<u8>, bool)>,
    stderr_task: tokio::task::JoinHandle<(Vec<u8>, bool)>,
) -> Option<String> {
    let ((stdout, stdout_truncated), (stderr, stderr_truncated)) =
        tokio::join!(collect_stream(stdout_task), collect_stream(stderr_task));
    format_hook_output(&stdout, stdout_truncated, &stderr, stderr_truncated)
}

fn format_hook_output(
    stdout: &[u8],
    stdout_truncated: bool,
    stderr: &[u8],
    stderr_truncated: bool,
) -> Option<String> {
    let out = String::from_utf8_lossy(stdout);
    let err = String::from_utf8_lossy(stderr);
    let out = out.trim();
    let err = err.trim();
    let combined = match (out.is_empty(), err.is_empty()) {
        (true, true) => return None,
        (false, true) => out.to_owned(),
        (true, false) => err.to_owned(),
        (false, false) => format!("{out}\n{err}"),
    };
    if combined.chars().count() > MAX_HOOK_LOG_CHARS || stdout_truncated || stderr_truncated {
        let mut text: String = combined
            .chars()
            .take(MAX_HOOK_LOG_CHARS.saturating_sub(3))
            .collect();
        text.push_str("...");
        Some(text)
    } else {
        Some(combined)
    }
}

#[allow(clippy::too_many_arguments)]
fn log_hook_failure(
    hook: HookKind,
    ticket: &Ticket,
    cwd: &Path,
    exit_code: Option<i32>,
    signal: Option<i32>,
    duration_ms: u64,
    output: Option<&str>,
    reason: &str,
) {
    if hook.is_fatal() {
        tracing::error!(
            event = "hook_failed",
            hook = hook.as_str(),
            issue_id = %ticket.id,
            issue_identifier = %ticket.identifier,
            path = %cwd.display(),
            exit_code,
            signal,
            duration_ms,
            output,
            %reason,
        );
    } else {
        tracing::warn!(
            event = "hook_failed",
            hook = hook.as_str(),
            issue_id = %ticket.id,
            issue_identifier = %ticket.identifier,
            path = %cwd.display(),
            exit_code,
            signal,
            duration_ms,
            output,
            %reason,
        );
    }
}

fn log_hook_timeout(
    hook: HookKind,
    ticket: &Ticket,
    cwd: &Path,
    timeout_ms: u64,
    duration_ms: u64,
    output: Option<&str>,
) {
    if hook.is_fatal() {
        tracing::error!(
            event = "hook_timed_out",
            hook = hook.as_str(),
            issue_id = %ticket.id,
            issue_identifier = %ticket.identifier,
            path = %cwd.display(),
            timeout_ms,
            duration_ms,
            output,
        );
    } else {
        tracing::warn!(
            event = "hook_timed_out",
            hook = hook.as_str(),
            issue_id = %ticket.id,
            issue_identifier = %ticket.identifier,
            path = %cwd.display(),
            timeout_ms,
            duration_ms,
            output,
        );
    }
}
