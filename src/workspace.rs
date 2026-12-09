use crate::tracker::Ticket;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        process::ExitStatusExt,
    },
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{process::Command, sync::watch, time::timeout};

#[derive(Clone)]
pub struct Workspaces {
    root: PathBuf,
    source: PathBuf,
}

const OWNER: &str = ".git/meloetta-owner";

fn failure(reason: &'static str) -> io::Error {
    io::Error::other(reason)
}

fn no_symlinks(path: &Path) -> io::Result<()> {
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
        Ok(Self { root, source })
    }

    pub fn path(&self, ticket: &Ticket) -> PathBuf {
        self.root.join(key(&ticket.identifier))
    }

    fn validation_marker(&self, identifier: &str) -> PathBuf {
        self.root
            .join(format!(".meloetta-validation-{}", key(identifier)))
    }

    pub fn validation_suspended(&self, ticket: &Ticket) -> io::Result<bool> {
        match fs::symlink_metadata(self.validation_marker(&ticket.identifier)) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub fn suspend_validation(&self, ticket: &Ticket) -> io::Result<()> {
        match fs::File::create_new(self.validation_marker(&ticket.identifier)) {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub fn resume_validation(&self, identifier: &str) -> io::Result<()> {
        fs::remove_file(self.validation_marker(identifier))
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
        clone
            .args(["clone", "--no-local", "--"])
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
        let head = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(staging.path())
            .kill_on_drop(true)
            .output()
            .await?;
        if !head.status.success() {
            return Err(failure("cannot identify cloned commit"));
        }
        let commit = String::from_utf8_lossy(&head.stdout);
        fs::write(staging.path().join(OWNER), &ticket.id)?;
        if *stop.borrow() {
            return Err(failure("workspace preparation cancelled"));
        }
        fs::rename(staging.path(), &path)?;
        tracing::info!(event = "workspace_created", issue_id = %ticket.id, commit = commit.trim());
        Ok(path)
    }

    pub fn cleanup(&self, ticket: &Ticket) -> io::Result<()> {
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
}

pub(crate) fn git(cwd: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(cwd)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["--no-replace-objects", "-c", "core.hooksPath=/dev/null"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    for name in ["PATH", "SSL_CERT_FILE", "SSL_CERT_DIR", "GIT_SSL_CAINFO"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

pub(crate) async fn git_head(cwd: &Path) -> Result<String, String> {
    let mut command = git(cwd);
    if !std::fs::symlink_metadata(cwd.join(".git")).is_ok_and(|meta| meta.is_dir()) {
        return Err("workspace: expected the ticket Git directory".into());
    }
    let output = timeout(
        Duration::from_secs(10),
        command
            .arg("--git-dir=.git")
            .args(["rev-parse", "--verify", "HEAD^{commit}"])
            .stdout(Stdio::piped())
            .output(),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .filter(|output| output.status.success())
    .ok_or("workspace: cannot resolve the current HEAD")?;
    String::from_utf8(output.stdout).map_err(|_| "workspace: invalid Git output".into())
}
