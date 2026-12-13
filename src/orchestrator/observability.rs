use super::snapshot;
use crate::{
    dashboard::{SavedIssue, Totals},
    workflow::AgentKind,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::OpenOptions,
    io::{self, BufReader},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

const VERSION: u32 = 1;

pub(super) struct Store {
    path: PathBuf,
    scope: String,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u32,
    scope: String,
    metrics_by_agent: HashMap<AgentKind, AgentTotals>,
    recent_results: Vec<SavedIssue>,
}

#[derive(Serialize, Deserialize)]
struct AgentTotals {
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: u64,
    seconds_running: f64,
}

impl From<Totals> for AgentTotals {
    fn from(totals: Totals) -> Self {
        Self {
            input_tokens: totals.input_tokens,
            output_tokens: totals.output_tokens,
            total_tokens: totals.total_tokens,
            seconds_running: totals.runtime.as_secs_f64(),
        }
    }
}

impl TryFrom<AgentTotals> for Totals {
    type Error = &'static str;

    fn try_from(totals: AgentTotals) -> Result<Self, Self::Error> {
        Ok(Self {
            input_tokens: totals.input_tokens,
            output_tokens: totals.output_tokens,
            total_tokens: totals.total_tokens,
            runtime: Duration::try_from_secs_f64(totals.seconds_running)
                .map_err(|_| "invalid_duration")?,
        })
    }
}

#[derive(Default)]
pub(super) struct Restored {
    pub metrics_by_agent: HashMap<AgentKind, Totals>,
    pub recent_results: Vec<SavedIssue>,
}

impl Store {
    pub fn new(root: &Path, workflow: Option<&Path>, repository: &str) -> Self {
        let mut hash = Sha256::new();
        if let Some(workflow) = workflow {
            hash.update(workflow.as_os_str().as_encoded_bytes());
        }
        // A filesystem path cannot contain a NUL byte.
        hash.update([0]);
        hash.update(repository.to_ascii_lowercase());
        let scope = format!("{:x}", hash.finalize());
        let path = root.join(format!(".meloetta-observability-{scope}.json"));
        Self { path, scope }
    }

    pub fn restore(&self) -> Restored {
        match self.read() {
            Ok(restored) => restored,
            Err(reason) => {
                tracing::warn!(event = "observability_read_failed", path = %self.path.display(), reason);
                Restored::default()
            }
        }
    }

    fn read(&self) -> Result<Restored, &'static str> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&self.path)
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => "missing",
                _ => "unreadable",
            })?;
        if !file.metadata().map_err(|_| "unreadable")?.is_file() {
            return Err("unreadable");
        }
        let snapshot: Snapshot =
            serde_json::from_reader(BufReader::new(file)).map_err(|error| {
                if error.is_io() {
                    "unreadable"
                } else {
                    "invalid_json"
                }
            })?;
        if snapshot.version != VERSION {
            return Err("unsupported_version");
        }
        if snapshot.scope != self.scope {
            return Err("scope_mismatch");
        }
        let metrics_by_agent = snapshot
            .metrics_by_agent
            .into_iter()
            .map(|(agent, totals)| Ok((agent, totals.try_into()?)))
            .collect::<Result<_, &'static str>>()?;
        Ok(Restored {
            metrics_by_agent,
            recent_results: snapshot.recent_results,
        })
    }

    pub fn save(
        &self,
        metrics_by_agent: &HashMap<AgentKind, Totals>,
        recent_results: Vec<SavedIssue>,
    ) -> bool {
        let snapshot = Snapshot {
            version: VERSION,
            scope: self.scope.clone(),
            metrics_by_agent: metrics_by_agent
                .iter()
                .map(|(&agent, &totals)| (agent, totals.into()))
                .collect(),
            recent_results,
        };
        match snapshot::write(&self.path, &snapshot) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(event = "observability_write_failed", path = %self.path.display(),
                    kind = ?error.kind());
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn replaces_a_private_snapshot_atomically() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path(), None, "test/project");
        let mut totals = HashMap::from([(
            AgentKind::Codex,
            Totals {
                input_tokens: 15,
                runtime: Duration::from_millis(1250),
                ..Totals::default()
            },
        )]);
        assert!(store.save(&totals, Vec::new()));
        let previous = fs::File::open(&store.path).unwrap();
        assert_eq!(
            previous.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );

        totals.get_mut(&AgentKind::Codex).unwrap().input_tokens = 20;
        assert!(store.save(&totals, Vec::new()));
        let previous: Snapshot = serde_json::from_reader(previous).unwrap();
        assert_eq!(
            previous.metrics_by_agent[&AgentKind::Codex].input_tokens,
            15
        );
        let current = store.restore();
        assert_eq!(current.metrics_by_agent[&AgentKind::Codex].input_tokens, 20);
        assert_eq!(
            current.metrics_by_agent[&AgentKind::Codex].runtime,
            Duration::from_millis(1250)
        );
        assert_eq!(root.path().read_dir().unwrap().count(), 1);
    }

    #[test]
    fn rejects_a_copied_snapshot_from_a_different_repository_or_workflow() {
        let root = tempfile::tempdir().unwrap();
        let workflow = root.path().join("WORKFLOW.md");
        let store = Store::new(root.path(), Some(&workflow), "test/Project");
        let same = Store::new(root.path(), Some(&workflow), "TEST/project");
        assert_eq!(same.path, store.path);
        assert!(store.save(&HashMap::new(), Vec::new()));
        assert!(same.read().is_ok());
        let other_repo = Store::new(root.path(), Some(&workflow), "test/other");
        let other_workflow = Store::new(
            root.path(),
            Some(&root.path().join("OTHER.md")),
            "test/project",
        );
        for other in [other_repo, other_workflow] {
            assert_ne!(other.path, store.path);
            assert_eq!(other.read().err(), Some("missing"));
            fs::copy(&store.path, &other.path).unwrap();
            assert_eq!(other.read().err(), Some("scope_mismatch"));
        }
    }

    #[test]
    fn a_failed_replace_leaves_no_temporary_file() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path(), None, "test/project");
        fs::create_dir(&store.path).unwrap();
        assert!(!store.save(&HashMap::new(), Vec::new()));
        assert!(store.path.is_dir());
        assert_eq!(root.path().read_dir().unwrap().count(), 1);
    }
}
