# Modèle de données — Signaler les blocages définitifs sur le ticket GitHub (GH-70)

## 1. Configuration workflow (`src/workflow.rs`)

### `GitHubBlockedSettings`

| Champ | Type | Défaut | Validation |
| --- | --- | --- | --- |
| `label` | `Option<String>` | `None` | Si présent : non vide après `.trim()`, aucun caractère de contrôle, distinct (insensible à la casse) de chaque entrée de `tracker.required_labels`. |
| `comment` | `bool` | `false` | Booléen strict YAML (`deny_unknown_fields`). |

Méthodes :
- `is_active(&self) -> bool` : `self.label.is_some() || self.comment`.

### `GitHubPublishSettings` (extension)

| Champ | Type | Sérialisation |
| --- | --- | --- |
| `base` | `String` | Existant |
| `review` | `Option<GitHubReviewSettings>` | Existant |
| `blocked` | `Option<GitHubBlockedSettings>` | `#[serde(default, skip_serializing_if = "Option::is_none")]` |

Méthodes ajoutées :
- `GitHubPublishSettings::same_review_target(&self, other: &Self) -> bool` : compare `base` et `review`.
- `Workflow::has_blocked_label(&self, ticket: &Ticket) -> bool` : vrai si `github_publish.blocked.label` est configuré et présent dans `ticket.labels` (comparaison normalisée).

## 2. Interface interne d’agent (`src/agent.rs`)

### `BlockedReport`

| Champ | Type | Description |
| --- | --- | --- |
| `agent_kind` | `Option<AgentKind>` | Agent qui exécutait la tentative, ou `None` pour un blocage purement orchestrateur (ex. `review_pull_blocked`, `publication_agent_unavailable`). |
| `reason` | `String` | Code stable du motif d’échec définitif (ex. `antigravity_permission_denied`, `review_pull_blocked`). |
| `excerpt` | `Option<String>` | Extrait sanitisé et borné (`<= 500` caractères, secrets masqués, `<!--` échappé), omis si absent ou vide après sanitisation. |

### Extension de `trait Agent`

- `fn report_blocked(&self, _ticket: &Ticket, _report: &BlockedReport) -> impl Future<Output = Result<(), String>> + Send` (défaut : `Ok(())`).

## 3. État d’orchestration (`src/orchestrator.rs`)

- `Running<T>` conserve `last_excerpt: Option<String>`, mis à jour lors des `SessionEvent::Activity` (`turn_summary` ou `ActivityStatus::Failed`).
- Transitions déclenchant `Orchestrator::report_blocked` (uniquement si `github_publish.blocked` est actif) :
  - `SessionEvent::Finished` avec `Outcome::Permanent(reason)` (hors `shutting_down`, dans le périmètre actif).
  - `dispatch` sur `publication_agent_unavailable`.
  - `start` sur `prompt_render_failed`.
  - `can_start` sur `workspace_handoff_failed`.
  - `follow_review` sur `ReviewOutcome::Blocked` (`review_pull_blocked`).
- Transitions ne déclenchant **jamais** `report_blocked` : `Outcome::Completed`, `Outcome::LocalHandoff`, `Outcome::HandedOff`, `Outcome::ReviewReady`, `Outcome::Transient`, `Outcome::QuotaExhausted`, `Outcome::Cancelled`.
