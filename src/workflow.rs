use crate::tracker::{Routing, Ticket, normalized};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Settings {
    pub tracker: TrackerSettings,
    pub workspace: WorkspaceSettings,
    pub hooks: HooksSettings,
    pub polling: Polling,
    pub agent: AgentSettings,
    pub codex: CodexSettings,
    pub antigravity: AntigravitySettings,
    pub grok: GrokSettings,
    pub claude: ClaudeSettings,
    pub github_publish: Option<GitHubPublishSettings>,
    pub notifications: Option<NotificationsSettings>,
    pub server: ServerSettings,
}

#[derive(Deserialize)]
struct RawSettings {
    tracker: RawTrackerSettings,
    workspace: WorkspaceSettings,
    #[serde(default)]
    hooks: HooksSettings,
    #[serde(default)]
    polling: Polling,
    #[serde(default)]
    agent: AgentSettings,
    #[serde(default)]
    codex: CodexSettings,
    #[serde(default)]
    antigravity: AntigravitySettings,
    #[serde(default)]
    grok: GrokSettings,
    #[serde(default)]
    claude: ClaudeSettings,
    github_publish: Option<GitHubPublishSettings>,
    #[serde(default)]
    notifications: Option<NotificationsSettings>,
    #[serde(default)]
    server: ServerSettings,
}

impl Settings {
    pub fn notification_secret_envs(&self) -> Vec<String> {
        self.notifications
            .as_ref()
            .map_or_else(Vec::new, NotificationsSettings::secret_env_names)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    PrPublished,
    ReviewReady,
    CiFailed,
    AttemptFailed,
    QuotaWait,
}

impl NotificationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PrPublished => "pr_published",
            Self::ReviewReady => "review_ready",
            Self::CiFailed => "ci_failed",
            Self::AttemptFailed => "attempt_failed",
            Self::QuotaWait => "quota_wait",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsSettings {
    pub ntfy: Option<NtfySettings>,
}

impl NotificationsSettings {
    pub fn secret_env_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Some(ntfy) = &self.ntfy {
            for name in ntfy.declared_env_vars() {
                if !names.iter().any(|existing: &String| existing == name) {
                    names.push(name.to_owned());
                }
            }
        }
        names
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NtfySettings {
    #[serde(deserialize_with = "required_strict_string")]
    pub url: String,
    #[serde(default, deserialize_with = "optional_strict_string")]
    pub token: Option<String>,
    #[serde(default = "default_notification_events")]
    pub events: Vec<NotificationKind>,
    #[serde(default = "default_ntfy_timeout_ms")]
    pub timeout_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedNtfySettings {
    pub url: String,
    pub token: Option<String>,
    pub events: Vec<NotificationKind>,
    pub timeout: Duration,
}

fn default_notification_events() -> Vec<NotificationKind> {
    vec![NotificationKind::PrPublished, NotificationKind::ReviewReady]
}

fn default_ntfy_timeout_ms() -> u64 {
    10_000
}

fn required_strict_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    match Value::deserialize(deserializer)? {
        Value::String(text) => Ok(text),
        _ => Err(serde::de::Error::custom("expected string")),
    }
}

fn is_valid_env_var_name(name: &str) -> bool {
    !name.is_empty()
        && !name.as_bytes()[0].is_ascii_digit()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn validate_ntfy_url(raw: &str) -> Result<(), String> {
    if raw.chars().any(char::is_control) {
        return Err("notifications.ntfy.url must not contain control characters".into());
    }
    let parsed = reqwest::Url::parse(raw)
        .map_err(|_| "notifications.ntfy.url must be a valid HTTP(S) topic URL".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none_or(|host| host.is_empty())
        || parsed.path().trim_matches('/').is_empty()
    {
        return Err("notifications.ntfy.url must be a valid HTTP(S) topic URL".into());
    }
    Ok(())
}

impl NtfySettings {
    pub fn declared_env_vars(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for candidate in [Some(self.url.as_str()), self.token.as_deref()]
            .into_iter()
            .flatten()
        {
            if let Some(name) = candidate.strip_prefix('$')
                && is_valid_env_var_name(name)
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        names
    }

    pub fn resolve(&self) -> Result<ResolvedNtfySettings, String> {
        self.resolve_with(|name| env::var(name).ok())
    }

    pub fn resolve_with<F>(&self, lookup: F) -> Result<ResolvedNtfySettings, String>
    where
        F: Fn(&str) -> Option<String>,
    {
        let url = if let Some(name) = self.url.strip_prefix('$') {
            if !is_valid_env_var_name(name) {
                return Err(
                    "notifications.ntfy.url must use a valid $VARIABLE reference or HTTP(S) URL"
                        .into(),
                );
            }
            let raw = lookup(name)
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| {
                    format!(
                        "notifications.ntfy.url is missing (environment variable ${name} is unset or empty)"
                    )
                })?;
            let trimmed = raw.trim();
            validate_ntfy_url(trimmed)?;
            trimmed.to_owned()
        } else {
            let trimmed = self.url.trim();
            validate_ntfy_url(trimmed)?;
            trimmed.to_owned()
        };

        let token = match self.token.as_deref() {
            None => None,
            Some(raw) => {
                if let Some(name) = raw.strip_prefix('$') {
                    if !is_valid_env_var_name(name) {
                        return Err(
                            "notifications.ntfy.token must use a valid $VARIABLE reference or nonempty token"
                                .into(),
                        );
                    }
                    match lookup(name).filter(|value| !value.trim().is_empty()) {
                        None => None,
                        Some(resolved) => {
                            if resolved.chars().any(char::is_control) {
                                return Err(
                                    "notifications.ntfy.token must not contain control characters"
                                        .into(),
                                );
                            }
                            Some(resolved.trim().to_owned())
                        }
                    }
                } else {
                    if raw.chars().any(char::is_control) {
                        return Err(
                            "notifications.ntfy.token must not contain control characters".into(),
                        );
                    }
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        return Err("notifications.ntfy.token must be nonempty".into());
                    }
                    Some(trimmed.to_owned())
                }
            }
        };

        if self.timeout_ms == 0 {
            return Err("notifications.ntfy.timeout_ms must be positive".into());
        }

        Ok(ResolvedNtfySettings {
            url,
            token,
            events: self.events.clone(),
            timeout: Duration::from_millis(self.timeout_ms),
        })
    }

    fn validate(&mut self) -> Result<(), String> {
        if self.timeout_ms == 0 {
            return Err("notifications.ntfy.timeout_ms must be positive".into());
        }
        if self.url.chars().any(char::is_control) {
            return Err("notifications.ntfy.url must not contain control characters".into());
        }
        let url_trimmed = self.url.trim();
        if url_trimmed.is_empty() {
            return Err("notifications.ntfy.url must be nonempty".into());
        }
        if let Some(name) = url_trimmed.strip_prefix('$') {
            if !is_valid_env_var_name(name) {
                return Err(
                    "notifications.ntfy.url must use a valid $VARIABLE reference or HTTP(S) URL"
                        .into(),
                );
            }
        } else {
            validate_ntfy_url(url_trimmed)?;
        }
        self.url = url_trimmed.to_owned();

        if let Some(token) = self.token.as_mut() {
            if token.chars().any(char::is_control) {
                return Err("notifications.ntfy.token must not contain control characters".into());
            }
            let trimmed = token.trim();
            if trimmed.is_empty() {
                return Err("notifications.ntfy.token must be nonempty".into());
            }
            if let Some(name) = trimmed.strip_prefix('$')
                && !is_valid_env_var_name(name)
            {
                return Err(
                    "notifications.ntfy.token must use a valid $VARIABLE reference or nonempty token"
                        .into(),
                );
            }
            *token = trimmed.to_owned();
        }

        let mut deduped = Vec::with_capacity(self.events.len());
        for kind in &self.events {
            if !deduped.contains(kind) {
                deduped.push(*kind);
            }
        }
        self.events = deduped;
        Ok(())
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerSettings {
    pub port: Option<u16>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GitHubPublishSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branches: Option<BranchPolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    pub base: String,
    pub review: Option<GitHubReviewSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<GitHubBlockedSettings>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BranchPolicy {
    pub sources: Vec<String>,
    pub targets: Vec<String>,
}

impl GitHubPublishSettings {
    pub fn repository<'a>(&'a self, tracker: &'a str) -> &'a str {
        self.repository.as_deref().unwrap_or(tracker)
    }

    pub fn head_repository<'a>(&'a self, tracker: &'a str) -> &'a str {
        self.head_repository
            .as_deref()
            .unwrap_or_else(|| self.repository(tracker))
    }

    pub fn same_review_target(&self, other: &Self, tracker: &str) -> bool {
        self.repository(tracker)
            .eq_ignore_ascii_case(other.repository(tracker))
            && self
                .head_repository(tracker)
                .eq_ignore_ascii_case(other.head_repository(tracker))
            && self.branches == other.branches
            && self.base == other.base
            && self.review == other.review
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitHubBlockedSettings {
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub comment: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutomaticReviewSettings {
    pub agent: AgentKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback: Vec<AgentKind>,
    pub instructions: String,
    pub max_rounds: std::num::NonZeroU32,
}

impl AutomaticReviewSettings {
    pub fn preference(&self) -> impl Iterator<Item = AgentKind> + '_ {
        std::iter::once(self.agent).chain(self.fallback.iter().copied())
    }
}

impl GitHubBlockedSettings {
    pub fn is_active(&self) -> bool {
        self.label.is_some() || self.status.is_some() || self.comment
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitHubReviewSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automatic: Option<AutomaticReviewSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub workflow: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackerKind {
    GitHub,
    GitHubProject,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OwnerType {
    User,
    Organization,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrackerSettings {
    kind: String,
    #[serde(default)]
    provider: BTreeMap<String, Value>,
    #[serde(default)]
    required_labels: Option<Vec<String>>,
    #[serde(default)]
    active_states: Option<Vec<String>>,
    #[serde(default)]
    terminal_states: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct RawGitHubProvider {
    repository: String,
    token: String,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct RawGitHubProjectProvider {
    owner: String,
    #[serde(default)]
    owner_type: Option<OwnerType>,
    project_number: u64,
    repository: String,
    token: String,
    #[serde(default)]
    status_field: Option<String>,
    #[serde(default)]
    priority_field: Option<String>,
    #[serde(default)]
    priority_values: BTreeMap<String, i64>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

pub struct TrackerSettings {
    pub kind: TrackerKind,
    pub provider: Provider,
    pub required_labels: Vec<String>,
    pub active_states: Vec<String>,
    pub terminal_states: Vec<String>,
}

impl TrackerSettings {
    pub(crate) fn routing(&self) -> Routing<'_> {
        Routing {
            active_states: &self.active_states,
            terminal_states: &self.terminal_states,
            required_labels: &self.required_labels,
        }
    }

    pub(crate) fn scope(&self) -> Cow<'_, str> {
        match &self.provider {
            Provider::GitHub(provider) => Cow::Borrowed(&provider.repository),
            Provider::GitHubProject(provider) => Cow::Owned(format!(
                "github_project:{}/{}/{}",
                provider.owner, provider.project_number, provider.repository
            )),
        }
    }

    pub fn issue_repository(&self) -> &str {
        self.provider.issue_repository()
    }

    pub(crate) fn matches_scope(&self, scope: &str) -> bool {
        self.scope().eq_ignore_ascii_case(scope)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GitHubProvider {
    pub assignee: Option<String>,
    pub repository: String,
    token: String,
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GitHubProjectProvider {
    pub assignee: Option<String>,
    pub owner: String,
    pub owner_type: Option<OwnerType>,
    pub project_number: u64,
    pub repository: String,
    pub(crate) token: String,
    pub status_field: String,
    pub priority_field: Option<String>,
    pub priority_values: BTreeMap<String, i64>,
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Provider {
    GitHub(GitHubProvider),
    GitHubProject(GitHubProjectProvider),
}

impl Provider {
    pub fn token_name(&self) -> &str {
        match self {
            Self::GitHub(provider) => &provider.token[1..],
            Self::GitHubProject(provider) => &provider.token[1..],
        }
    }

    pub fn token(&self) -> Result<String, String> {
        std::env::var(self.token_name())
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "tracker credential is missing".into())
    }

    pub fn issue_repository(&self) -> &str {
        match self {
            Self::GitHub(provider) => &provider.repository,
            Self::GitHubProject(provider) => &provider.repository,
        }
    }

    pub fn extra(&self) -> &BTreeMap<String, Value> {
        match self {
            Self::GitHub(provider) => &provider.extra,
            Self::GitHubProject(provider) => &provider.extra,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceSettings {
    pub root: PathBuf,
    pub source: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HooksSettings {
    pub after_create: Option<String>,
    pub before_run: Option<String>,
    pub after_run: Option<String>,
    pub before_remove: Option<String>,
    pub timeout_ms: u64,
}

impl Default for HooksSettings {
    fn default() -> Self {
        Self {
            after_create: None,
            before_run: None,
            after_run: None,
            before_remove: None,
            timeout_ms: 60_000,
        }
    }
}

impl HooksSettings {
    pub fn timeout(&self) -> Duration {
        Duration::from_millis(self.timeout_ms)
    }

    fn normalize(&mut self) {
        for script in [
            &mut self.after_create,
            &mut self.before_run,
            &mut self.after_run,
            &mut self.before_remove,
        ] {
            if script
                .as_deref()
                .is_some_and(|value| value.trim().is_empty())
            {
                *script = None;
            }
        }
    }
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
    pub kind: AgentKind,
    pub fallback: Vec<AgentKind>,
    pub max_concurrent_agents: u64,
    #[serde(deserialize_with = "state_limits")]
    max_concurrent_agents_by_state: HashMap<String, u64>,
    pub max_turns: u64,
    pub max_retry_backoff_ms: u64,
    pub max_consecutive_failures: Option<u64>,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            kind: AgentKind::Codex,
            fallback: Vec::new(),
            max_concurrent_agents: 10,
            max_concurrent_agents_by_state: HashMap::new(),
            max_turns: 20,
            max_retry_backoff_ms: 300_000,
            max_consecutive_failures: None,
        }
    }
}

impl AgentSettings {
    pub fn state_limit(&self, state: &str) -> u64 {
        self.max_concurrent_agents_by_state
            .get(&normalized(state))
            .copied()
            .unwrap_or(self.max_concurrent_agents)
    }

    pub fn preference(&self) -> impl Iterator<Item = AgentKind> + '_ {
        std::iter::once(self.kind).chain(self.fallback.iter().copied())
    }
}

fn state_limits<'de, D>(deserializer: D) -> Result<HashMap<String, u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let entries = yaml_serde::Mapping::deserialize(deserializer)?;
    let mut limits = HashMap::<String, u64>::new();
    for (state, limit) in entries {
        let Some(state) = state
            .as_str()
            .map(normalized)
            .filter(|state| !state.is_empty())
        else {
            continue;
        };
        let Some(limit) = limit.as_u64().filter(|limit| *limit > 0) else {
            continue;
        };
        limits
            .entry(state)
            .and_modify(|previous| *previous = (*previous).min(limit))
            .or_insert(limit);
    }
    Ok(limits)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    #[default]
    Codex,
    Antigravity,
    Grok,
    Claude,
    #[serde(other)]
    Unknown,
}

impl AgentKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::Grok => "grok",
            Self::Claude => "claude",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AntigravitySettings {
    pub executable: PathBuf,
    pub turn_timeout_ms: u64,
    pub stall_timeout_ms: i64,
    #[serde(deserialize_with = "present_strict_string")]
    pub mode: Option<String>,
    #[serde(deserialize_with = "present_strict_string")]
    pub model: Option<String>,
}

impl Default for AntigravitySettings {
    fn default() -> Self {
        Self {
            executable: "agy".into(),
            turn_timeout_ms: 3_600_000,
            stall_timeout_ms: 300_000,
            mode: None,
            model: None,
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GrokSettings {
    pub executable: PathBuf,
    pub turn_timeout_ms: u64,
    pub stall_timeout_ms: i64,
    pub model: Option<String>,
    #[serde(deserialize_with = "reasoning_effort")]
    pub reasoning_effort: Option<String>,
    pub permission_mode: Option<String>,
    pub sandbox: Option<String>,
}

impl Default for GrokSettings {
    fn default() -> Self {
        Self {
            executable: "grok".into(),
            turn_timeout_ms: 3_600_000,
            stall_timeout_ms: 300_000,
            model: None,
            reasoning_effort: None,
            permission_mode: None,
            sandbox: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClaudeSettings {
    pub executable: PathBuf,
    pub turn_timeout_ms: u64,
    pub stall_timeout_ms: i64,
    pub model: Option<String>,
    #[serde(deserialize_with = "reasoning_effort")]
    pub reasoning_effort: Option<String>,
    pub permission_mode: Option<String>,
}

impl Default for ClaudeSettings {
    fn default() -> Self {
        Self {
            executable: "claude".into(),
            turn_timeout_ms: 3_600_000,
            stall_timeout_ms: 300_000,
            model: None,
            reasoning_effort: None,
            permission_mode: None,
        }
    }
}

impl ClaudeSettings {
    fn validate(&mut self) -> Result<(), String> {
        self.executable = expand_local_path(&self.executable, "claude.executable")?;
        if self.turn_timeout_ms == 0 {
            return Err("claude.turn_timeout_ms must be positive".into());
        }
        if self
            .model
            .as_deref()
            .is_some_and(|model| model.trim().is_empty())
        {
            return Err("claude.model must be nonempty".into());
        }
        if self.permission_mode.as_deref().is_some_and(|mode| {
            !matches!(
                mode,
                "default"
                    | "manual"
                    | "acceptEdits"
                    | "plan"
                    | "auto"
                    | "dontAsk"
                    | "bypassPermissions"
            )
        }) {
            return Err("claude.permission_mode must be one of default, manual, acceptEdits, plan, auto, dontAsk, or bypassPermissions".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct CodexSettings {
    pub command: String,
    #[serde(deserialize_with = "optional_strict_string")]
    pub model: Option<String>,
    #[serde(deserialize_with = "reasoning_effort")]
    pub reasoning_effort: Option<String>,
    pub approval_policy: Option<Value>,
    #[serde(deserialize_with = "optional_strict_string")]
    pub thread_sandbox: Option<String>,
    pub turn_sandbox_policy: Option<Value>,
    pub read_timeout_ms: u64,
    pub turn_timeout_ms: u64,
    pub stall_timeout_ms: i64,
}

fn optional_strict_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    match Option::<Value>::deserialize(deserializer)? {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(serde::de::Error::custom("expected string")),
    }
}

fn reasoning_effort<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let Some(value) = optional_strict_string(deserializer)? else {
        return Ok(None);
    };
    if value.trim().is_empty()
        || value.contains(['\n', '\r', '\0', '\u{85}', '\u{2028}', '\u{2029}'])
    {
        return Err(serde::de::Error::custom(
            "reasoning_effort must be a nonempty single-line string",
        ));
    }
    Ok(Some(value.trim().to_owned()))
}

fn present_strict_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    // Let workflow validation name the field when its YAML value is blank.
    let text = optional_strict_string(deserializer)?.unwrap_or_default();
    Ok(Some(text))
}

impl Default for CodexSettings {
    fn default() -> Self {
        Self {
            command: "codex app-server".into(),
            model: None,
            reasoning_effort: None,
            approval_policy: None,
            thread_sandbox: None,
            turn_sandbox_policy: None,
            read_timeout_ms: 5_000,
            turn_timeout_ms: 3_600_000,
            stall_timeout_ms: 300_000,
        }
    }
}

fn valid_codex_text(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(char::is_control)
}

fn validate_codex_options(codex: &CodexSettings) -> Result<(), String> {
    if codex
        .model
        .as_deref()
        .is_some_and(|model| model.trim().is_empty())
    {
        return Err("codex.model must be nonempty".into());
    }
    if let Some(policy) = &codex.approval_policy {
        let valid = match policy {
            Value::String(text) => valid_codex_text(text),
            Value::Object(map) if !map.is_empty() => map
                .get("granular")
                .is_none_or(|granular| granular.as_object().is_some_and(|m| !m.is_empty())),
            _ => false,
        };
        if !valid {
            return Err(
                "codex.approval_policy must be a nonempty string or a nonempty object".into(),
            );
        }
    }
    if codex
        .thread_sandbox
        .as_deref()
        .is_some_and(|sandbox| !valid_codex_text(sandbox))
    {
        return Err("codex.thread_sandbox must be a nonempty single-line string".into());
    }
    if let Some(policy) = &codex.turn_sandbox_policy {
        let valid = policy.as_object().is_some_and(|map| {
            map.get("type")
                .and_then(Value::as_str)
                .is_some_and(valid_codex_text)
                && map.get("writableRoots").is_none_or(|roots| {
                    roots.as_array().is_some_and(|items| {
                        items
                            .iter()
                            .all(|item| item.as_str().is_some_and(valid_codex_text))
                    })
                })
        });
        if !valid {
            return Err(
                "codex.turn_sandbox_policy must be an object with a nonempty string type".into(),
            );
        }
    }
    Ok(())
}

#[derive(Clone)]
pub(crate) struct PromptRenderer {
    body: String,
    publication_base: Option<String>,
    publication_issue_prefix: String,
    review_label: Option<String>,
    review_status: Option<String>,
    review_workflow: Option<String>,
}

impl PromptRenderer {
    pub(crate) fn render(&self, ticket: &Ticket, attempt: Option<u32>) -> Result<String, String> {
        let template = liquid::ParserBuilder::with_stdlib()
            .build()
            .and_then(|parser| parser.parse(&self.body))
            .map_err(|_| "invalid workflow prompt template".to_string())?;
        let variables = liquid::object!({
            "issue": liquid::to_object(ticket).map_err(|_| "cannot represent ticket in prompt")?,
            "attempt": attempt,
            "publication_base": self.publication_base.as_deref(),
            "publication_issue_prefix": self.publication_issue_prefix,
            "review_label": self.review_label.as_deref(),
            "review_status": self.review_status.as_deref(),
            "review_workflow": self.review_workflow.as_deref(),
        });
        template
            .render(&variables)
            .map_err(|_| "cannot render workflow prompt".into())
    }
}

fn prompt_renderer(settings: &Settings, body: String) -> PromptRenderer {
    let publication = settings.github_publish.as_ref();
    let review = publication.and_then(|settings| settings.review.as_ref());
    let tracker = settings.tracker.issue_repository();
    let publication_issue_prefix = publication
        .filter(|settings| !settings.repository(tracker).eq_ignore_ascii_case(tracker))
        .map_or(String::new(), |_| tracker.to_owned());
    PromptRenderer {
        body,
        publication_base: publication.map(|settings| settings.base.clone()),
        publication_issue_prefix,
        review_label: review.and_then(|settings| settings.label.clone()),
        review_status: review.and_then(|settings| settings.status.clone()),
        review_workflow: review.map(|settings| settings.workflow.clone()),
    }
}

pub struct Workflow {
    pub settings: Settings,
    renderer: PromptRenderer,
}

fn open() -> Vec<String> {
    vec!["open".into()]
}
fn closed() -> Vec<String> {
    vec!["closed".into()]
}

fn normalize_list_ordered(values: Vec<String>) -> Vec<String> {
    let mut normalized_values = Vec::new();
    for value in values {
        let item = normalized(&value);
        if !item.is_empty() && !normalized_values.contains(&item) {
            normalized_values.push(item);
        }
    }
    normalized_values
}

fn validate_token_ref(token: &str) -> Result<(), String> {
    let name = token.strip_prefix('$').unwrap_or_default();
    if !is_valid_env_var_name(name) {
        return Err("tracker token must use a $VARIABLE reference".into());
    }
    Ok(())
}

fn parse_tracker_settings(mut raw: RawTrackerSettings) -> Result<TrackerSettings, String> {
    let assignee = raw
        .provider
        .remove("assignee")
        .map(|value| {
            value
                .as_str()
                .map(str::trim)
                .filter(|login| {
                    !login.is_empty()
                        && login
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
                .map(str::to_ascii_lowercase)
                .ok_or("tracker.provider.assignee must be a GitHub login")
        })
        .transpose()?;
    let provider_value = Value::Object(raw.provider.into_iter().collect());
    match raw.kind.as_str() {
        "github" => {
            let active_states = normalize_list_ordered(raw.active_states.unwrap_or_else(open));
            let terminal_states =
                normalize_list_ordered(raw.terminal_states.unwrap_or_else(closed));
            let required_labels = normalize_list_ordered(raw.required_labels.unwrap_or_default());
            if active_states.is_empty() || terminal_states.is_empty() || required_labels.is_empty()
            {
                return Err("states and routing labels must be configured".into());
            }
            let provider: RawGitHubProvider = serde_json::from_value(provider_value)
                .map_err(|_| "invalid or unsupported workflow configuration".to_string())?;
            if repository_parts(&provider.repository).is_none() {
                return Err("expected GitHub tracker with an owner/repository scope".into());
            }
            validate_token_ref(&provider.token)?;
            if active_states != ["open"] || terminal_states != ["closed"] {
                return Err("GitHub tracker requires open and closed states".into());
            }
            Ok(TrackerSettings {
                kind: TrackerKind::GitHub,
                provider: Provider::GitHub(GitHubProvider {
                    assignee,
                    repository: provider.repository,
                    token: provider.token,
                    extra: provider.extra,
                }),
                required_labels,
                active_states,
                terminal_states,
            })
        }
        "github_project" => {
            let active_states = normalize_list_ordered(raw.active_states.unwrap_or_default());
            let terminal_states = normalize_list_ordered(raw.terminal_states.unwrap_or_default());
            let required_labels = normalize_list_ordered(raw.required_labels.unwrap_or_default());
            if active_states.is_empty() || terminal_states.is_empty() {
                return Err(
                    "GitHub Project tracker requires nonempty active_states and terminal_states"
                        .into(),
                );
            }
            if active_states
                .iter()
                .any(|state| terminal_states.contains(state))
            {
                return Err(
                    "GitHub Project tracker requires disjoint active_states and terminal_states"
                        .into(),
                );
            }
            let provider: RawGitHubProjectProvider = serde_json::from_value(provider_value)
                .map_err(|_| "invalid or unsupported workflow configuration".to_string())?;
            if !valid_segment(&provider.owner) {
                return Err("GitHub Project tracker requires a valid owner".into());
            }
            if provider.project_number == 0 {
                return Err("GitHub Project tracker requires a positive project_number".into());
            }
            if repository_parts(&provider.repository).is_none() {
                return Err("GitHub Project tracker requires an owner/repository target".into());
            }
            validate_token_ref(&provider.token)?;
            let status_field = match provider.status_field {
                Some(field) => {
                    let trimmed = field.trim();
                    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                        return Err(
                            "GitHub Project tracker status_field must be nonempty and single-line"
                                .into(),
                        );
                    }
                    trimmed.to_owned()
                }
                None => "Status".to_owned(),
            };
            let priority_field = match provider.priority_field {
                Some(field) => {
                    let trimmed = field.trim();
                    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                        return Err(
                            "GitHub Project tracker priority_field must be nonempty and single-line"
                                .into(),
                        );
                    }
                    Some(trimmed.to_owned())
                }
                None => None,
            };
            let mut priority_values = BTreeMap::new();
            for (label, rank) in provider.priority_values {
                let key = normalized(&label);
                if key.is_empty() || label.chars().any(char::is_control) {
                    return Err(
                        "GitHub Project tracker priority_values keys must be nonempty and single-line"
                            .into(),
                    );
                }
                if !(1..=4).contains(&rank) {
                    return Err(
                        "GitHub Project tracker priority_values levels must be between 1 and 4"
                            .into(),
                    );
                }
                priority_values.insert(key, rank);
            }
            Ok(TrackerSettings {
                kind: TrackerKind::GitHubProject,
                provider: Provider::GitHubProject(GitHubProjectProvider {
                    assignee,
                    owner: provider.owner,
                    owner_type: provider.owner_type,
                    project_number: provider.project_number,
                    repository: provider.repository,
                    token: provider.token,
                    status_field,
                    priority_field,
                    priority_values,
                    extra: provider.extra,
                }),
                required_labels,
                active_states,
                terminal_states,
            })
        }
        _ => Err("expected GitHub tracker (`github` or `github_project`)".into()),
    }
}

pub(crate) fn valid_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub(crate) fn repository_parts(repository: &str) -> Option<(&str, &str)> {
    repository
        .split_once('/')
        .filter(|(owner, name)| valid_segment(owner) && valid_segment(name))
}

fn expand_local_path(path: &Path, field: &str) -> Result<PathBuf, String> {
    let value = path
        .to_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{field} requires a nonempty path"))?;
    let mut parts = value.split('$');
    let mut expanded = OsString::from(parts.next().unwrap_or_default());
    for part in parts {
        if !matches!(
            part.as_bytes().first(),
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_')
        ) {
            expanded.push("$");
            expanded.push(part);
            continue;
        }
        let end = part
            .find(|character: char| !character.is_ascii_alphanumeric() && character != '_')
            .unwrap_or(part.len());
        let (name, suffix) = part.split_at(end);
        let value = env::var_os(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                format!("{field} references unset or empty environment variable ${name}")
            })?;
        expanded.push(value);
        expanded.push(suffix);
    }

    let path = PathBuf::from(expanded);
    if let Ok(suffix) = path.strip_prefix("~") {
        let home = env::home_dir()
            .filter(|home| home.is_absolute())
            .ok_or_else(|| format!("cannot resolve home directory for {field}"))?;
        return Ok(home.join(suffix));
    }
    Ok(path)
}

impl Workflow {
    pub fn load(path: &Path) -> Result<Self, String> {
        Self::parse_at(path, &Self::read(path)?)
    }

    pub(crate) fn read(path: &Path) -> Result<String, String> {
        fs::read_to_string(path)
            .map_err(|error| format!("cannot read workflow '{}': {error}", path.display()))
    }

    pub(crate) fn parse_at(path: &Path, content: &str) -> Result<Self, String> {
        let mut workflow = Self::parse(content)?;
        let workspace = &mut workflow.settings.workspace;
        workspace.root = expand_local_path(&workspace.root, "workspace.root")?;
        workspace.source = expand_local_path(&workspace.source, "workspace.source")?;
        if workspace.root.is_relative() {
            let directory = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            // Resolve the workflow directory alone so workspace validation can still inspect the root.
            workspace.root = fs::canonicalize(directory)
                .map_err(|error| format!("cannot resolve workflow directory: {error}"))?
                .join(&workspace.root);
        }
        Ok(workflow)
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
        let raw: RawSettings = yaml_serde::from_str(&yaml)
            .map_err(|_| "invalid or unsupported workflow configuration".to_string())?;
        let tracker = parse_tracker_settings(raw.tracker)?;
        let mut settings = Settings {
            tracker,
            workspace: raw.workspace,
            hooks: raw.hooks,
            polling: raw.polling,
            agent: raw.agent,
            codex: raw.codex,
            antigravity: raw.antigravity,
            grok: raw.grok,
            claude: raw.claude,
            github_publish: raw.github_publish,
            notifications: raw.notifications,
            server: raw.server,
        };
        let tracker = &settings.tracker;
        if settings
            .agent
            .fallback
            .iter()
            .enumerate()
            .any(|(index, kind)| {
                *kind == settings.agent.kind || settings.agent.fallback[..index].contains(kind)
            })
        {
            return Err("agent.kind and agent.fallback must list distinct agents".into());
        }
        if settings
            .antigravity
            .mode
            .as_deref()
            .is_some_and(|mode| !matches!(mode, "accept-edits" | "auto"))
        {
            return Err("antigravity.mode must be one of accept-edits or auto".into());
        }
        if settings
            .antigravity
            .model
            .as_deref()
            .is_some_and(|model| model.trim().is_empty())
        {
            return Err("antigravity.model must be nonempty".into());
        }
        for kind in settings.agent.preference() {
            match kind {
                AgentKind::Unknown => {
                    return Err(
                        "unknown agent.kind or agent.fallback; expected codex, antigravity, grok, or claude"
                            .into(),
                    );
                }
                AgentKind::Antigravity if settings.antigravity.turn_timeout_ms == 0 => {
                    return Err("antigravity.turn_timeout_ms must be positive".into());
                }
                AgentKind::Claude => settings.claude.validate()?,
                AgentKind::Grok => {
                    if settings.grok.turn_timeout_ms == 0 {
                        return Err("grok.turn_timeout_ms must be positive".into());
                    }
                    if settings
                        .grok
                        .model
                        .as_deref()
                        .is_some_and(|model| model.trim().is_empty())
                    {
                        return Err("grok.model must be nonempty".into());
                    }
                    if settings
                        .grok
                        .permission_mode
                        .as_deref()
                        .is_some_and(|mode| {
                            !matches!(
                                mode,
                                "default"
                                    | "acceptEdits"
                                    | "auto"
                                    | "dontAsk"
                                    | "bypassPermissions"
                                    | "plan"
                            )
                        })
                    {
                        return Err(
                            "grok.permission_mode must be one of default, acceptEdits, auto, dontAsk, bypassPermissions, or plan"
                                .into(),
                        );
                    }
                    if settings
                        .grok
                        .sandbox
                        .as_deref()
                        .is_some_and(|sandbox| sandbox.trim().is_empty())
                    {
                        return Err("grok.sandbox must be nonempty".into());
                    }
                }
                AgentKind::Codex
                    if settings.codex.read_timeout_ms == 0
                        || settings.codex.turn_timeout_ms == 0
                        || settings.codex.command.trim().is_empty() =>
                {
                    return Err(
                        "expected a nonempty Codex command and positive Codex timeouts".into(),
                    );
                }
                _ => {}
            }
        }
        validate_codex_options(&settings.codex)?;
        if settings
            .github_publish
            .as_ref()
            .and_then(|publication| publication.head_repository.as_deref())
            .is_some_and(|repository| repository_parts(repository).is_none())
        {
            return Err("github_publish.head_repository must have the form owner/repo".into());
        }
        if settings
            .github_publish
            .as_ref()
            .and_then(|publication| publication.repository.as_deref())
            .is_some_and(|repository| repository_parts(repository).is_none())
        {
            return Err("github_publish.repository must have the form owner/repo".into());
        }
        if let Some(review) = settings
            .github_publish
            .as_mut()
            .and_then(|publication| publication.review.as_mut())
        {
            if let Some(policy) = &review.automatic {
                let configured = |kind: AgentKind| {
                    settings
                        .agent
                        .preference()
                        .any(|candidate| candidate == kind && candidate != AgentKind::Unknown)
                };
                if policy.instructions.trim().is_empty() || !configured(policy.agent) {
                    return Err(
                        "review.automatic requires instructions and an agent in agent.kind or fallback"
                            .into(),
                    );
                }
                if policy.fallback.contains(&AgentKind::Unknown) {
                    return Err(
                        "unknown review.automatic.fallback; expected codex, antigravity, grok, or claude"
                            .into(),
                    );
                }
                if policy.fallback.iter().enumerate().any(|(index, kind)| {
                    *kind == policy.agent || policy.fallback[..index].contains(kind)
                }) {
                    return Err(
                        "review.automatic.agent and review.automatic.fallback must list distinct agents"
                            .into(),
                    );
                }
                if policy.fallback.iter().any(|kind| !configured(*kind)) {
                    return Err(
                        "review.automatic.fallback agents must be listed in agent.kind or agent.fallback"
                            .into(),
                    );
                }
            }
            let valid_workflow = valid_segment(&review.workflow)
                && review
                    .workflow
                    .rsplit_once('.')
                    .is_some_and(|(name, ext)| !name.is_empty() && matches!(ext, "yml" | "yaml"));
            match tracker.kind {
                TrackerKind::GitHub => {
                    if review.status.is_some() {
                        return Err("review.status is not supported with github tracker".into());
                    }
                    let Some(label) = review.label.as_mut() else {
                        return Err(
                            "GitHub review requires a routing label and a CI workflow file".into(),
                        );
                    };
                    *label = normalized(label);
                    if !tracker.required_labels.contains(label) || !valid_workflow {
                        return Err(
                            "GitHub review requires a routing label and a CI workflow file".into(),
                        );
                    }
                }
                TrackerKind::GitHubProject => {
                    if review.label.is_some() {
                        return Err("review.label is not supported with github_project".into());
                    }
                    let Some(status) = review.status.as_mut() else {
                        return Err(
                            "GitHub Project review requires a target status and a CI workflow file"
                                .into(),
                        );
                    };
                    let trimmed = status.trim();
                    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                        return Err(
                            "github_publish.review.status must be nonempty and single-line".into(),
                        );
                    }
                    let key = normalized(trimmed);
                    if tracker.active_states.contains(&key)
                        || tracker.terminal_states.contains(&key)
                    {
                        return Err("review.status must not be an active or terminal state".into());
                    }
                    if !valid_workflow {
                        return Err(
                            "GitHub Project review requires a target status and a CI workflow file"
                                .into(),
                        );
                    }
                    *status = trimmed.to_owned();
                }
            }
        }
        if let Some(blocked) = settings
            .github_publish
            .as_mut()
            .and_then(|publication| publication.blocked.as_mut())
        {
            match tracker.kind {
                TrackerKind::GitHub => {
                    if blocked.status.is_some() {
                        return Err("blocked.status is not supported with github tracker".into());
                    }
                    if let Some(label) = blocked.label.as_mut() {
                        let trimmed = label.trim();
                        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                            return Err(
                                "github_publish.blocked.label must be nonempty and single-line"
                                    .into(),
                            );
                        }
                        if tracker.required_labels.contains(&normalized(trimmed)) {
                            return Err(
                                "github_publish.blocked.label must not match a routing label"
                                    .into(),
                            );
                        }
                        *label = trimmed.to_owned();
                    }
                }
                TrackerKind::GitHubProject => {
                    if blocked.label.is_some() {
                        return Err("blocked.label is not supported with github_project".into());
                    }
                    if let Some(status) = blocked.status.as_mut() {
                        let trimmed = status.trim();
                        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                            return Err(
                                "github_publish.blocked.status must be nonempty and single-line"
                                    .into(),
                            );
                        }
                        let key = normalized(trimmed);
                        if tracker.active_states.contains(&key)
                            || tracker.terminal_states.contains(&key)
                        {
                            return Err(
                                "blocked.status must not be an active or terminal state".into()
                            );
                        }
                        *status = trimmed.to_owned();
                    }
                }
            }
        }
        if settings.hooks.timeout_ms == 0 {
            return Err("hooks.timeout_ms must be positive".into());
        }
        settings.hooks.normalize();
        if let Some(ntfy) = settings
            .notifications
            .as_mut()
            .and_then(|notifications| notifications.ntfy.as_mut())
        {
            ntfy.validate()?;
        }
        if settings.agent.max_consecutive_failures == Some(0) {
            return Err("agent.max_consecutive_failures must be positive".into());
        }
        if settings.agent.max_concurrent_agents == 0
            || settings.agent.max_turns == 0
            || settings.agent.max_retry_backoff_ms == 0
            || settings.polling.interval_ms == 0
        {
            return Err(
                "expected positive concurrency, max_turns, polling interval and retry backoff"
                    .into(),
            );
        }
        let prompt = lines.collect::<Vec<_>>().join("\n");
        let body = if prompt.trim().is_empty() {
            "You are working on an issue from the configured tracker.".to_owned()
        } else {
            prompt
        };
        liquid::ParserBuilder::with_stdlib()
            .build()
            .and_then(|parser| parser.parse(&body))
            .map_err(|_| "invalid workflow prompt template".to_string())?;
        let renderer = prompt_renderer(&settings, body);
        Ok(Self { settings, renderer })
    }

    pub(crate) fn prompt_renderer(&self) -> PromptRenderer {
        self.renderer.clone()
    }

    pub fn render(&self, ticket: &Ticket, attempt: Option<u32>) -> Result<String, String> {
        self.renderer.render(ticket, attempt)
    }

    pub fn poll_interval(&self) -> Duration {
        Duration::from_millis(self.settings.polling.interval_ms)
    }

    pub fn terminal(&self, ticket: &Ticket) -> bool {
        self.settings.tracker.routing().terminal(&ticket.state)
    }

    pub fn has_blocked_label(&self, ticket: &Ticket) -> bool {
        let Some(target) = self
            .settings
            .github_publish
            .as_ref()
            .and_then(|publication| publication.blocked.as_ref())
            .and_then(|blocked| blocked.label.as_deref())
            .map(normalized)
        else {
            return false;
        };
        ticket
            .labels
            .iter()
            .any(|label| normalized(label) == target)
    }

    pub fn eligible(&self, ticket: &Ticket) -> bool {
        ticket.valid()
            && ticket.dispatchable
            && !self.has_blocked_label(ticket)
            && self.settings.tracker.routing().matches(ticket)
    }
}
