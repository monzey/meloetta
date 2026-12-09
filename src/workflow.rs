use crate::tracker::{Ticket, normalized};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub tracker: TrackerSettings,
    pub workspace: WorkspaceSettings,
    #[serde(default)]
    pub polling: Polling,
    #[serde(default)]
    pub agent: AgentSettings,
    #[serde(default)]
    pub codex: CodexSettings,
    pub github_publish: Option<GitHubPublishSettings>,
    pub validation: Option<ValidationSettings>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationSettings {
    pub command: Vec<String>,
    #[serde(default = "validation_timeout")]
    pub timeout_ms: u64,
}

fn validation_timeout() -> u64 {
    900_000
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitHubPublishSettings {
    pub base: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackerSettings {
    kind: String,
    pub provider: Provider,
    pub required_labels: Vec<String>,
    #[serde(default = "open")]
    pub active_states: Vec<String>,
    #[serde(default = "closed")]
    pub terminal_states: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub repository: String,
    token: String,
}

impl Provider {
    pub fn token_name(&self) -> &str {
        &self.token[1..]
    }

    pub fn token(&self) -> Result<String, String> {
        std::env::var(self.token_name())
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "tracker credential is missing".into())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceSettings {
    pub root: PathBuf,
    pub source: PathBuf,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Polling {
    pub interval_ms: u64,
}

impl Default for Polling {
    fn default() -> Self {
        Self {
            interval_ms: 30_000,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentSettings {
    max_concurrent_agents: u64,
    pub max_turns: u64,
    pub max_retry_backoff_ms: u64,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            max_concurrent_agents: 1,
            max_turns: 20,
            max_retry_backoff_ms: 300_000,
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodexSettings {
    pub command: String,
    pub read_timeout_ms: u64,
    pub turn_timeout_ms: u64,
}

impl Default for CodexSettings {
    fn default() -> Self {
        Self {
            command: "codex app-server".into(),
            read_timeout_ms: 5_000,
            turn_timeout_ms: 3_600_000,
        }
    }
}

pub struct Workflow {
    pub settings: Settings,
    template: liquid::Template,
}

fn open() -> Vec<String> {
    vec!["open".into()]
}
fn closed() -> Vec<String> {
    vec!["closed".into()]
}

pub(crate) fn valid_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

impl Workflow {
    pub fn load(path: &Path) -> Result<Self, String> {
        let content =
            fs::read_to_string(path).map_err(|error| format!("cannot read workflow: {error}"))?;
        Self::parse(&content)
    }

    pub fn parse(content: &str) -> Result<Self, String> {
        let mut lines = content.lines();
        if lines.next() != Some("---") {
            return Err("workflow must start with YAML front matter".into());
        }
        let mut yaml = String::new();
        loop {
            match lines.next() {
                Some("---") => break,
                Some(line) => {
                    yaml.push_str(line);
                    yaml.push('\n');
                }
                None => return Err("unterminated workflow front matter".into()),
            }
        }
        let mut settings: Settings = yaml_serde::from_str(&yaml)
            .map_err(|_| "invalid or unsupported workflow configuration".to_string())?;
        let tracker = &mut settings.tracker;
        for values in [
            &mut tracker.active_states,
            &mut tracker.terminal_states,
            &mut tracker.required_labels,
        ] {
            *values = values
                .iter()
                .map(|value| normalized(value))
                .filter(|value| !value.is_empty())
                .collect();
            values.sort_unstable();
            values.dedup();
            if values.is_empty() {
                return Err("states and routing labels must be configured".into());
            }
        }
        let repository = tracker.provider.repository.split('/').collect::<Vec<_>>();
        let token = tracker.provider.token.strip_prefix('$').unwrap_or_default();
        if tracker.kind != "github"
            || repository.len() != 2
            || !repository.iter().all(|s| valid_segment(s))
        {
            return Err("expected GitHub tracker with an owner/repository scope".into());
        }
        if token.is_empty()
            || token.as_bytes()[0].is_ascii_digit()
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("tracker token must use a $VARIABLE reference".into());
        }
        if tracker.active_states != ["open"] || tracker.terminal_states != ["closed"] {
            return Err("GitHub tracker requires open and closed states".into());
        }
        if settings.agent.max_concurrent_agents != 1
            || settings.agent.max_turns == 0
            || settings.agent.max_retry_backoff_ms == 0
            || settings.polling.interval_ms == 0
            || settings.codex.read_timeout_ms == 0
            || settings.codex.turn_timeout_ms == 0
            || settings.codex.command.trim().is_empty()
        {
            return Err(
                "expected a single slot, a nonempty agent command, and positive max_turns and timeouts"
                    .into(),
            );
        }
        if let Some(validation) = &settings.validation
            && (validation.timeout_ms == 0
                || !validation
                    .command
                    .first()
                    .is_some_and(|path| Path::new(path).is_absolute())
                || validation.command.iter().any(|arg| arg.contains('\0')))
        {
            return Err("validation requires an absolute executable and a positive timeout".into());
        }
        let prompt = lines.collect::<Vec<_>>().join("\n");
        let body = if prompt.trim().is_empty() {
            "You are working on an issue from the configured tracker."
        } else {
            &prompt
        };
        let template = liquid::ParserBuilder::with_stdlib()
            .build()
            .and_then(|parser| parser.parse(body))
            .map_err(|_| "invalid workflow prompt template".to_string())?;
        Ok(Self { settings, template })
    }

    pub fn render(&self, ticket: &Ticket, attempt: Option<u32>) -> Result<String, String> {
        let variables = liquid::object!({
            "issue": liquid::to_object(ticket).map_err(|_| "cannot represent ticket in prompt")?,
            "attempt": attempt,
            "publication_base": self.settings.github_publish.as_ref().map(|settings| &settings.base),
            "host_validation": self.settings.validation.is_some()
        });
        self.template
            .render(&variables)
            .map_err(|_| "cannot render workflow prompt".into())
    }

    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.settings.polling.interval_ms)
    }

    pub fn terminal(&self, ticket: &Ticket) -> bool {
        self.settings
            .tracker
            .terminal_states
            .contains(&normalized(&ticket.state))
    }

    pub fn eligible(&self, ticket: &Ticket) -> bool {
        ticket.valid()
            && ticket.dispatchable
            && !self.terminal(ticket)
            && self
                .settings
                .tracker
                .active_states
                .contains(&normalized(&ticket.state))
            && self
                .settings
                .tracker
                .required_labels
                .iter()
                .all(|label| ticket.labels.contains(label))
    }
}
