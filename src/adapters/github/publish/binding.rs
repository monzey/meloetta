use super::{Publisher, valid_sha};
use crate::workflow::BranchPolicy;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Binding {
    repository: String,
    // Absent on historical single-repository associations: the head is the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    head_repository: Option<String>,
    source: String,
    target: String,
    // Reserve the branch before pushing, including when GitHub loses the POST reply.
    pub number: Option<u64>,
    pub commit: String,
}

fn valid_branch(name: &str) -> bool {
    !name.starts_with(['-', '/'])
        && !name.starts_with("refs/")
        && !name.contains('\0')
        && std::process::Command::new("git")
            .env_clear()
            .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
            .args(["check-ref-format", &format!("refs/heads/{name}")])
            .status()
            .is_ok_and(|s| s.success())
}

fn valid_rule(rule: &str) -> bool {
    match rule.strip_suffix('*') {
        Some(prefix) => !prefix.is_empty() && valid_branch(&format!("{prefix}x")),
        None => valid_branch(rule),
    }
}

fn matches_rule(rule: &str, name: &str) -> bool {
    match rule.strip_suffix('*') {
        Some(prefix) => name.len() > prefix.len() && name.starts_with(prefix),
        None => name == rule,
    }
}

impl Publisher {
    pub fn with_policy(
        mut self,
        policy: impl Into<Option<BranchPolicy>>,
        root: &Path,
    ) -> Result<Self, String> {
        self.policy = policy.into();
        if let Some(p) = &self.policy
            && (p.sources.is_empty()
                || p.targets.is_empty()
                || p.targets.iter().any(|t| !valid_rule(t))
                || p.sources.iter().any(|s| {
                    let name = s.replace("{issue}", "1");
                    if name.ends_with('/') {
                        !valid_branch(name.trim_end_matches('/')) || name.ends_with("//")
                    } else {
                        !valid_rule(&name)
                    }
                }))
        {
            return Err("github_publish.branches requires valid sources and targets".into());
        }
        self.registry = Some(
            root.join(".meloetta-publications")
                .join(self.tracker_repository.to_ascii_lowercase()),
        );
        Ok(self)
    }

    pub(super) fn targets(&self) -> &[String] {
        self.policy.as_ref().map_or_else(
            || std::slice::from_ref(&self.base),
            |p| p.targets.as_slice(),
        )
    }

    pub(super) fn allows_target(&self, target: &str) -> bool {
        valid_branch(target)
            && self.targets().iter().any(|rule| matches_rule(rule, target))
            && self.binding.as_ref().is_none_or(|b| b.target == target)
    }

    pub(super) fn legacy_branch(&self, issue: u64) -> String {
        format!("{}/GH-{issue}", self.branch_prefix)
    }

    pub(super) fn select(&mut self, issue: u64, source: &str, target: &str) -> Result<(), String> {
        let allowed = self.policy.as_ref().map_or_else(
            || source == self.legacy_branch(issue),
            |p| {
                p.sources.iter().any(|pattern| {
                    let name = pattern.replace("{issue}", &issue.to_string());
                    if name.ends_with('/') {
                        source.starts_with(&name)
                    } else {
                        matches_rule(&name, source)
                    }
                })
            },
        );
        if !allowed
            || !valid_branch(source)
            || !self.allows_target(target)
            || self
                .targets()
                .iter()
                .any(|t| matches_rule(&t.to_ascii_lowercase(), &source.to_ascii_lowercase()))
            || source.eq_ignore_ascii_case(&self.base)
            || self
                .binding
                .as_ref()
                .is_some_and(|b| b.source != source || b.target != target)
        {
            return Err(
                "request: branches outside publication scope or changed association".into(),
            );
        }
        self.source = Some(source.into());
        self.base = target.into();
        Ok(())
    }

    pub(super) fn can_lookup(&self, issue: u64) -> bool {
        self.binding.is_some()
            || self.policy.is_none()
            || self
                .clone()
                .select(issue, &self.legacy_branch(issue), &self.base)
                .is_ok()
    }

    pub(super) fn resume(&self, issue: u64) -> Result<Self, String> {
        let mut scope = self.clone();
        let Some(dir) = &self.registry else {
            return Ok(scope);
        };
        let bytes = match fs::read(dir.join(format!("{issue}.json"))) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(scope),
            Err(_) => return Err("cannot read publication registry".into()),
        };
        let binding: Binding =
            serde_json::from_slice(&bytes).map_err(|_| "invalid publication registry")?;
        let head = binding
            .head_repository
            .as_deref()
            .unwrap_or(&binding.repository);
        if !binding.repository.eq_ignore_ascii_case(&self.repository)
            || !head.eq_ignore_ascii_case(self.head_name())
            || !valid_sha(&binding.commit)
            || binding.number == Some(0)
        {
            return Err("invalid publication identity".into());
        }
        scope.select(issue, &binding.source, &binding.target)?;
        scope.binding = Some(binding);
        Ok(scope)
    }

    pub(super) fn save(&self, issue: u64, number: Option<u64>, commit: &str) -> Result<(), String> {
        let Some(dir) = &self.registry else {
            return Ok(());
        };
        let binding = Binding {
            repository: self.repository.clone(),
            head_repository: self.fork.as_ref().map(|fork| fork.repository.clone()),
            source: self.branch(issue),
            target: self.base.clone(),
            number,
            commit: commit.into(),
        };
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(dir)?;
            let file = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer(file.as_file(), &binding)?;
            file.as_file().sync_all()?;
            file.persist(dir.join(format!("{issue}.json")))?;
            Ok(())
        };
        write().map_err(|_| "cannot persist publication identity".into())
    }
}
