# Modèle de données — GH-71

## 1. Configuration (`src/workflow.rs`)

### `AgentSettings`

| Champ | Type | Défaut | Validation |
| --- | --- | --- | --- |
| `max_consecutive_failures` | `Option<u64>` | `None` (illimité) | Si `Some(n)`, exige `n >= 1` (`Some(0)` rejeté avec `"agent.max_consecutive_failures must be positive"` ; négatifs, flottants, chaînes et clés inconnues rejetés à la désérialisation YAML). |

## 2. État d’orchestration (`src/orchestrator.rs`)

### `Running<T>`

| Champ ajouté | Type | Rôle |
| --- | --- | --- |
| `consecutive_failures` | `u64` | Nombre d’échecs consécutifs déjà accumulés par ce ticket avant le lancement de la tentative active. |

### `Retry`

| Champ ajouté | Type | Rôle |
| --- | --- | --- |
| `consecutive_failures` | `u64` | Nombre d’échecs consécutifs accumulés et transportés jusqu’à la prochaine exécution ou vérification CI. |

## 3. Persistance de reprise (`src/orchestrator/recovery.rs`)

### `SavedRetry`

| Champ ajouté | Type | Sérialisation | Rôle |
| --- | --- | --- | --- |
| `consecutive_failures` | `u64` | `#[serde(default)]` | Persiste le compteur dans `.meloetta-recovery-*.json` (`version = 1`), rétrocompatible avec les fichiers existants (`0` par défaut si absent). |

## 4. Transitions d’état du compteur

| Événement | Compteur suivant | Action si plafond atteint (`next >= limit`) |
| --- | --- | --- |
| Nouveau dispatch depuis `poll()` | `0` | N/A (`limit >= 1`) |
| Conflit post-remise depuis `scan_ready_reviews()` | `0` | N/A |
| `Outcome::Transient(_)` (hors `review_target` / `Withdrawn`) | `prev + 1` | Converti en `Outcome::Permanent("max_failures_reached")` -> `failed`, `blocked`, `report_blocked` |
| `ReviewOutcome::Failed` ou `ReviewOutcome::Changed` | `prev + 1` | `observe(awaiting_review=false)`, `failed` (`max_failures_reached`), `blocked`, `report_blocked` (extrait = `run_url` ou `pull_url`) |
| `retry_due()` hors suivi CI après abaissement/reprise | `prev` | Si `prev >= limit` : `failed` (`max_failures_reached`), `blocked`, `report_blocked` sans lancement |
| `agent_quota_exhausted`, `agent_quota_wait`, `slot_unavailable`, `ci_waiting`, `ci_check_unavailable`, `issue_refresh_failed` (avant lancement), `continuation`, `publication_agent_required`, `pr_merge_conflict`, `attempt_interrupted` | `prev` (inchangé) | Aucune |
| `review_ready`, `ReviewOutcome::Ready`, `local_handoff` (hors publication), `HandedOff`, `Withdrawn` | Réinitialisé (ticket retiré de `running`/`pending`, prochain cycle à `0`) | Aucune |
