# Tâches — Plafond d’échecs consécutifs par ticket (GH-71)

**Entrées** : `specs/GH-71-max-consecutive-failures/spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/failure-limit.md`, `quickstart.md`

## Phase 1 : Configuration et validation (`US3`, socle)

**Objectif** : Exposer et valider `agent.max_consecutive_failures` dans le schéma de workflow sans casser les configurations existantes.

**Test indépendant** : `cargo test --locked --test workflow` valide l’absence (`None`), les valeurs strictement positives (`1`, `5`, `u64::MAX`) et le rejet des valeurs invalides (`0`, `-1`, `1.5`, `"five"`, `true`).

- [X] T001 [US3] Ajouter `pub max_consecutive_failures: Option<u64>` (défaut `None`) à `AgentSettings` et rejeter `Some(0)` avec `"agent.max_consecutive_failures must be positive"` dans `src/workflow.rs`
- [X] T002 [P] [US3] Ajouter les tests unitaires de parsing et validation de `agent.max_consecutive_failures` (absent, `null`, `1`, `5`, `u64::MAX`, `0`, `-1`, `1.5`, texte, booléen) dans `tests/workflow.rs`

---

## Phase 2 : Plafond d’échecs consécutifs dans l’orchestrateur (`US1` — MVP)

**Objectif** : Compter les échecs consécutifs imputables au ticket (`Outcome::Transient` hors `ci_waiting`, `ReviewOutcome::Failed`, `ReviewOutcome::Changed`) et basculer en échec définitif `max_failures_reached` dès que le plafond est atteint, avec journalisation, tableau de bord et signalement `report_blocked`.

**Test indépendant** : `cargo test --locked --test orchestration` confirme l’arrêt exact au `N`-ième échec transitoire, CI ou mixte avec motif `max_failures_reached`, la mise à jour du tableau de bord (`failed`, `awaiting_review: false`) et l’appel à `report_blocked`, ainsi que le maintien du comportement illimité si le champ est absent.

- [X] T003 [US1] Définir `const MAX_FAILURES_REACHED: &str = "max_failures_reached"` et ajouter `consecutive_failures: u64` à `Running` et `Retry` en propageant le compteur sur tous les appels internes (`poll`, `scan_ready_reviews`, `dispatch`, `start`, `queue`, `interrupted_retry`) dans `src/orchestrator.rs`
- [X] T004 [US1] Incrémenter `consecutive_failures` sur `Outcome::Transient` (hors `review_target`/`Withdrawn`) et sur `ReviewOutcome::Failed`/`ReviewOutcome::Changed` dans `follow_review`, puis basculer en échec définitif `max_failures_reached` (journal structuré `attempt_blocked`, `dashboard.record("failed", Some("max_failures_reached"), true)`, `awaiting_review = false` en suivi CI, `self.blocked.insert`, `report_blocked` avec dernier extrait ou `run_url`/`pull_url`) dès que `consecutive_failures >= limit` dans `src/orchestrator.rs`
- [X] T005 [US1] Ajouter les tests d’intégration couvrant le plafond sur échecs transitoires (`N = 1` et `N = 3`), sur échecs CI suivis (`ReviewOutcome::Failed`), sur séquence mixte transitoire + CI, sur le tableau de bord et `report_blocked`, ainsi que sur l’absence de plafond dans `tests/orchestration.rs`

---

## Phase 3 : Exclusions et réinitialisation du compteur (`US2`)

**Objectif** : Garantir que les attentes non imputables au ticket n’incrémentent jamais le compteur et que toute remise réussie, nouvelle révision humaine ou relance manuelle le remet à zéro.

**Test indépendant** : `cargo test --locked --test orchestration` vérifie que `agent_quota_exhausted`, `agent_quota_wait`, `slot_unavailable`, `ci_waiting` et `ci_check_unavailable` conservent le compteur intact, et qu’une remise (`review_ready` ou `local_handoff`) suivie d’une nouvelle révision ou d’une relance manuelle repart de `0`.

- [X] T006 [US2] Vérifier et maintenir l’invariance de `consecutive_failures` sur `agent_quota_exhausted`, `agent_quota_wait`, `slot_unavailable`, `ci_waiting`, `ci_check_unavailable`, `issue_refresh_failed` avant lancement, `continuation`, `publication_agent_required`, `pr_merge_conflict` et `attempt_interrupted`, et sa réinitialisation à `0` après `review_ready`, `local_handoff`, retrait/révision humaine ou relance manuelle dans `src/orchestrator.rs`
- [X] T007 [US2] Ajouter les tests d’intégration couvrant les exclusions (`agent_quota_exhausted`/`agent_quota_wait`, `slot_unavailable`, `ci_waiting`/`ci_check_unavailable`) et les réinitialisations (`review_ready` + nouvelle révision humaine, `local_handoff` + retrait du marqueur de remise locale) dans `tests/orchestration.rs`

---

## Phase 4 : Rechargement à chaud et persistance de reprise (`US3`)

**Objectif** : Appliquer à chaud les modifications de `agent.max_consecutive_failures` et persister/restaurer `consecutive_failures` de façon rétrocompatible dans `.meloetta-recovery-*.json`.

**Test indépendant** : `cargo test --locked --test orchestration` vérifie le rechargement à chaud (abaissement bloquant immédiatement une relance non-CI sans lancer de tentative, préservation d’un `ci_waiting` en cours, relèvement/suppression du plafond, rejet d’une valeur invalide) et la persistance/restauration à travers un redémarrage (y compris fichier historique sans `consecutive_failures`).

- [X] T008 [US3] Ajouter `#[serde(default)] consecutive_failures: u64` à `SavedRetry` (sérialisation et restauration rétrocompatible en `version = 1`) dans `src/orchestrator/recovery.rs`
- [X] T009 [US3] Mettre à jour `reload_workflow()` pour réveiller immédiatement (`due = Instant::now()`) les relances en attente hors suivi CI (`retry.review.is_none()`) dont `consecutive_failures >= limit`, et vérifier ce seuil dans `retry_due()` après `reconcile_retry()` avant `has_slot()`/`dispatch()` pour basculer directement en `max_failures_reached` dans `src/orchestrator.rs`
- [X] T010 [US3] Ajouter les tests d’intégration couvrant le rechargement à chaud de `agent.max_consecutive_failures` (abaissement sur relance en attente, relèvement/suppression, valeur invalide ignorée, préservation d’un `ci_waiting`) et la persistance/restauration de `consecutive_failures` (y compris fichier de reprise historique sans champ) dans `tests/orchestration.rs`

---

## Phase 5 : Observabilité opérateur et documentation (`US4`)

**Objectif** : Afficher un libellé français clair pour `max_failures_reached` dans le tableau de bord et les commentaires de blocage GitHub, et documenter la fonctionnalité dans `README.md`.

**Test indépendant** : `npm --prefix dashboard test` et `cargo test --locked --lib` valident les libellés français de `max_failures_reached` ; la relecture de `README.md` confirme la documentation complète.

- [X] T011 [P] [US4] Ajouter `max_failures_reached: 'Plafond d’échecs consécutifs atteint'` dans `reasons` de `dashboard/src/labels.js`
- [X] T012 [P] [US4] Ajouter un test unitaire vérifiant `reason('max_failures_reached')` dans `dashboard/src/labels.test.js`
- [X] T013 [P] [US4] Ajouter `"max_failures_reached" => "Plafond d’échecs consécutifs atteint".into()` dans `readable_reason` de `src/adapters/github/publish/blocked.rs` et un test de formatage/marqueur associé dans `src/adapters/github/publish/tests.rs`
- [X] T014 [P] [US4] Documenter `agent.max_consecutive_failures`, les événements comptés/exclus, la réinitialisation, la persistance de reprise et le motif `max_failures_reached` dans `README.md`

---

## Phase 6 : Vérification finale et contrôle de conformité

- [X] T015 Exécuter la suite Cargo locale sans socket (`cargo test --locked --lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace`) et les tests du tableau de bord (`npm --prefix dashboard test`)
- [X] T016 Relire le diff complet par rapport aux critères d’acceptation de GH-71, à `spec.md`, `plan.md`, `tasks.md` et à la constitution

---

## Dépendances et ordre d’exécution

- **Phase 1 (`T001`–`T002`)** : Socle bloquant pour les phases 2 à 4.
- **Phase 2 (`T003`–`T005`)** : Dépend de `T001` ; livre le MVP (`US1`).
- **Phase 3 (`T006`–`T007`)** : Dépend de `T003`–`T004` (`US2`).
- **Phase 4 (`T008`–`T010`)** : Dépend de `T003`–`T004` (`US3`).
- **Phase 5 (`T011`–`T014`)** : Parallélisable dès que le code `max_failures_reached` est fixé (`US4`).
- **Phase 6 (`T015`–`T016`)** : Dépend de toutes les phases précédentes.

## Exemple d’exécution parallèle

- Phase 5 : exécuter `T011`, `T012`, `T013` et `T014` en parallèle (fichiers distincts : `dashboard/src/labels.js`, `dashboard/src/labels.test.js`, `src/adapters/github/publish/blocked.rs` + `tests.rs`, `README.md`).

## Stratégie d’implémentation

- **MVP incrémental** : Phase 1 (`workflow.rs`) → Phase 2 (`US1`, plafond et arrêt définitif) → Phase 3 (`US2`, exclusions et réinitialisations) → Phase 4 (`US3`, rechargement à chaud et persistance `recovery.rs`) → Phase 5 (`US4`, tableau de bord, commentaire GitHub, `README.md`) → Phase 6 (vérifications complètes).
