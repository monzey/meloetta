# Recherche et décisions de conception — GH-71

## 1. Nom canonique du code de motif : `max_failures_reached`

- **Décision** : Utiliser `max_failures_reached` comme code unique de motif définitif dans les journaux (`reason = "max_failures_reached"`), le tableau de bord (`dashboard/src/labels.js`) et le commentaire de blocage GitHub (`src/adapters/github/publish/blocked.rs`), avec le libellé français « Plafond d’échecs consécutifs atteint ».
- **Justification** : Le ticket cite `attempt_limit_reached` en introduction puis `max_failures_reached` dans le comportement attendu. `max_failures_reached` reflète exactement la sémantique de `agent.max_consecutive_failures`, car seules les défaillances consécutives imputables au ticket sont comptées (et non le nombre brut de tentatives incluant quotas, créneaux occupés, continuations ou attentes CI).
- **Alternatives écartées** : `attempt_limit_reached` laisserait croire que toute tentative ou reprise (y compris bascule de quota ou tour de continuation) consomme le plafond.

## 2. Type du champ `agent.max_consecutive_failures`

- **Décision** : `pub max_consecutive_failures: Option<u64>` dans `AgentSettings` (`None` par défaut), validé par `settings.agent.max_consecutive_failures == Some(0)` -> erreur `"agent.max_consecutive_failures must be positive"`.
- **Justification** : Tous les autres plafonds numériques de `AgentSettings` (`max_concurrent_agents`, `max_turns`, `max_retry_backoff_ms`) utilisent `u64` et rejettent `0`, les entiers négatifs, les flottants et les chaînes. `Option<u64>` conserve une rétrocompatibilité totale (absence ou `null` = illimité) et accepte n’importe quel entier positif YAML jusqu’à `u64::MAX`.
- **Alternatives écartées** : `Option<NonZeroU64>` produirait un message générique de désérialisation YAML (`"invalid or unsupported workflow configuration"`) moins précis qu’une validation explicite sur `Some(0)` (tout en gardant le rejet serde pour les négatifs/flottants/chaînes).

## 3. Portée et stockage du compteur `consecutive_failures`

- **Décision** : Stocker `consecutive_failures: u64` directement sur `Running` et `Retry`, transmis explicitement entre `poll` (`0`), `dispatch`, `start`, `SessionEvent::Finished`, `follow_review`, `requeue_review`, `recover_merge_conflict`, `retry_due` et `SavedRetry`.
- **Justification** : Porter le compteur dans les structures de cycle de vie rend la réinitialisation structurellement garantie dès qu’un ticket quitte la boucle active (`review_ready`, `local_handoff`, retrait `withdrawn`, redémarrage après blocage) sans fuite mémoire dans une table séparée et sans risque d’oublier un site d’appel grâce au typage Rust.
- **Alternatives écartées** : Une `HashMap<String, u64>` séparée sur `Orchestrator` risquerait des fuites d’entrées pour les tickets terminés/retirés et des désynchronisations avec `recovery.rs`.

## 4. Classification exacte des événements (incrémentés / exclus / réinitialisés)

- **Incrémentés (+1)** :
  - `Outcome::Transient(_)` dans `SessionEvent::Finished` lorsqu’aucun suivi CI (`review_target`) ne prend le relais (inclut `agent_stalled`, timeouts, échecs de hooks, `base_sync_failed`, `workspace_clone_interrupted`, `*_publication_pending`, erreurs transitoires d’agent).
  - `ReviewOutcome::Failed` (`ci_failed`) et `ReviewOutcome::Changed` (`review_publication_changed`) dans `follow_review`, qui représentent les échecs de suivi de publication/CI déclenchant `retryable_failure`.
- **Exclus (compteur inchangé)** :
  - `Outcome::QuotaExhausted(_)` (`agent_quota_exhausted`) et `agent_quota_wait` (tous les agents compatibles suspendus).
  - `slot_unavailable` (concurrence saturée).
  - Passage en `ci_waiting` après `TrackReview`, `ReviewOutcome::Waiting` (`ci_waiting`), et `ReviewOutcome::Unavailable` (`ci_check_unavailable`, incident API GitHub transitoire).
  - `issue_refresh_failed` dans `retry_due` (erreur de lecture tracker avant tout lancement).
  - `Outcome::Completed` (`continuation`), `Outcome::LocalHandoff` vers publication (`publication_agent_required`), `ReviewOutcome::Conflicting(_)` (`pr_merge_conflict`), `review_handoff_pending` / `review_configuration_changed`, et `attempt_interrupted` (arrêt gracieux/crash du service).
- **Réinitialisés à `0`** :
  - `Outcome::ReviewReady` et `ReviewOutcome::Ready`.
  - `Outcome::LocalHandoff` (remise locale sans publication).
  - `Outcome::HandedOff`.
  - Retrait du ticket (`StopReason::Withdrawn` ou `reconcile_retry` retournant `Ok(None)`), suivi d’une nouvelle éligibilité (nouvelle révision humaine ou relance manuelle).
  - Nouveau cycle après `scan_ready_reviews` (conflit post-remise sur une PR déjà passée `review_ready`).

## 5. Rechargement à chaud et persistance de reprise

- **Décision** :
  - Sérialiser `consecutive_failures: u64` dans `recovery::SavedRetry` avec `#[serde(default)]` pour rester rétrocompatible avec `VERSION = 1` et les fichiers `.meloetta-recovery-*.json` existants.
  - Conserver `consecutive_failures` sans incrément dans `Running::interrupted_retry()`.
  - Dans `reload_workflow()`, réveiller immédiatement (`due = Instant::now()`) toute relance en attente hors suivi CI (`retry.review.is_none()`) dont `retry.consecutive_failures >= new_limit`.
  - Dans `retry_due()`, après `reconcile_retry()` réussi et avant `has_slot()`/`dispatch()`, si `retry.review.is_none()` et `consecutive_failures >= limit`, basculer immédiatement le ticket en échec définitif `max_failures_reached` sans lancer de nouvelle tentative.
- **Justification** : Évite d’attendre plusieurs minutes de backoff après abaissement du plafond, garantit qu’un ticket fermé ou retiré pendant l’attente est retiré proprement sans faux blocage, et laisse le suivi CI déjà en cours aller à son terme (pour permettre une réussite et une réinitialisation).
- **Alternatives écartées** : Bloquer directement dans `reload_workflow()` empêcherait la réconciliation asynchrone avec le tracker et le signalement GitHub asynchrone.
