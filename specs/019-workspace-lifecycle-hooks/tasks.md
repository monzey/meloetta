# Tasks: Exécuter les hooks du cycle de vie des workspaces

**Input**: Design documents from `specs/019-workspace-lifecycle-hooks/`
**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/workspace-hooks.md](contracts/workspace-hooks.md), [quickstart.md](quickstart.md)

**Tests**: Inclus pour chaque exigence observable conformément à la constitution (Principe V) et aux critères d’acceptation de GH-6.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallélisable (fichiers distincts, aucune dépendance sur une tâche incomplète)
- **[Story]**: Rattachement à la user story (`US1`, `US2`, `US3`)

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Vérifier le ciblage Spec Kit et la configuration d’ignorage locale avant les modifications.

- [X] T001 Vérifier que `.specify/feature.json` pointe sur `specs/019-workspace-lifecycle-hooks` et que `.gitignore` couvre les artefacts locaux de Cargo et devenv

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Mettre en place l’exécution commune des processus hooks, l’arrêt par groupe de processus et la journalisation structurée bornée.

**⚠️ CRITICAL**: Aucune user story d’exécution de hook ne peut être complétée tant que la fondation n’est pas prête.

- [X] T002 Exposer `pub(crate) async fn terminate(child: &mut Child)` dans `src/adapters/mod.rs` afin de réutiliser la terminaison par groupe de processus (`SIGTERM` puis `SIGKILL`) pour les hooks expirés ou annulés (FR-012)
- [X] T003 Implémenter le moteur d’exécution de hook (`HookKind`, `HookError`, `is_hook_error`, fonction prenant `script: &str` et `timeout: Duration`, exécution via `bash --noprofile --norc -lc <script>`, `cwd` vérifié sans lien symbolique sous `workspace.root`, `process_group(0)`, retrait de `MELOETTA_GITHUB_PUBLISH_TOKEN` et `removed_env`, vidage borné 4096 octets par flux avec troncature à 512 caractères, délai `timeout`, annulation optionnelle et journaux structurés `hook_started` / `hook_completed` / `hook_failed` / `hook_timed_out` / `hook_cancelled`) dans `src/workspace.rs` (FR-003, FR-012, FR-013)

**Checkpoint**: Le moteur d’exécution de hook et l’arrêt par groupe de processus sont prêts.

---

## Phase 3: User Story 1 - Configurer les hooks et le délai maximal dans le workflow (Priority: P1) 🎯 MVP

**Goal**: Permettre la configuration, la validation stricte et le rechargement à chaud de `hooks.{after_create,before_run,after_run,before_remove,timeout_ms}` dans `WORKFLOW.md`.

**Independent Test**: Exécuter `cargo test --test workflow` et le test de rechargement dans `tests/orchestration.rs` pour vérifier les défauts (`timeout_ms = 60000`), le rejet des valeurs invalides (`0`, négatives, flottantes, champs inconnus) et la réapplication à chaud.

### Tests for User Story 1

- [X] T004 [P] [US1] Mettre à jour `missing_invalid_and_out_of_profile_workflows_fail` (remplacer `hooks: {}` par une section inconnue) et ajouter les tests de parsing, valeur par défaut `60000` ms, normalisation des scripts vides/blancs à `None`, rejet des valeurs `timeout_ms <= 0` / non entières et des champs inconnus sous `hooks` dans `tests/workflow.rs` (FR-001, FR-002, SC-002)

### Implementation for User Story 1

- [X] T005 [US1] Ajouter `HooksSettings` (`#[serde(default, deny_unknown_fields)]`, champs optionnels `after_create`, `before_run`, `after_run`, `before_remove`, `timeout_ms: u64` défaut `60_000`) dans `Settings`, normaliser les scripts blancs à `None` et rejeter `timeout_ms == 0` dans `Workflow::parse` de `src/workflow.rs` (FR-001, FR-002)
- [X] T006 [US1] Étendre `Workspaces` avec `hooks: HooksSettings`, `removed_env: Vec<String>`, `with_hooks` et `with_removed_env` dans `src/workspace.rs`, puis câbler `config.hooks` et `tracker_secret` dans `configure` de `src/main.rs` et dans `Orchestrator::configured_workspaces` de `src/orchestrator.rs` pour appliquer les rechargements à chaud (FR-001, FR-003, FR-014)

**Checkpoint**: `hooks` est configuré, validé et propagé au démarrage et au rechargement à chaud.

---

## Phase 4: User Story 2 - Exécuter `after_create` et `before_run` comme prérequis bloquants (Priority: P1)

**Goal**: Exécuter `after_create` uniquement à la création du workspace et `before_run` avant chaque tentative d’agent, en bloquant la préparation ou la tentative en cas d’échec, de timeout ou d’annulation.

**Independent Test**: Exécuter les tests ciblés de `tests/workspace.rs` et `tests/orchestration.rs` vérifiant le `cwd`, la non-réexécution de `after_create` sur réutilisation, la suppression du répertoire partiel sur échec/timeout de `after_create`, et le blocage du lancement de l’agent sur échec/timeout de `after_create` ou `before_run`.

### Tests for User Story 2

- [X] T007 [P] [US2] Ajouter dans `tests/workspace.rs` les tests unitaires/intégration pour `after_create` (exécuté dans le workspace à la création seulement, pas sur réutilisation ; suppression du répertoire partiel et erreur en cas d’échec, timeout avec arrêt des sous-processus ou annulation ; suppression des jetons GitHub ; vérification des journaux structurés `hook_started`/`hook_failed`/`hook_timed_out` et troncature des sorties volumineuses) et `before_run` (exécuté dans le workspace, erreur en cas d’échec, timeout ou annulation) (FR-003, FR-004, FR-005, FR-006, FR-007, FR-012, FR-013, SC-001, SC-002, SC-003, SC-004)
- [X] T008 [P] [US2] Ajouter dans `tests/orchestration.rs` les tests d’orchestration vérifiant qu’un échec ou timeout de `after_create` annule la préparation sans lancer `before_run` ni l’agent ni `after_run` (avec relance), qu’un échec ou timeout de `before_run` bloque la tentative sans lancer l’agent ni `after_run` tout en conservant le workspace (avec relance), et que `after_create` ne se relance pas lors d’une deuxième tentative sur copie existante (FR-004, FR-005, FR-006, FR-007, SC-001, SC-003)

### Implementation for User Story 2

- [X] T009 [US2] Exécuter `after_create` dans `Workspaces::prepare` après renommage vers le chemin final du workspace (uniquement sur création), supprimer le répertoire partiel en cas d’échec/timeout/annulation, écrire `.git/meloetta-owner` uniquement après réussite, et ajouter `Workspaces::run_before_run` dans `src/workspace.rs` (FR-004, FR-005, FR-006, FR-007)
- [X] T010 [US2] Câbler `run_before_run` et le mappage explicite des erreurs/timeouts `after_create` et `before_run` (`after_create_hook_failed`, `after_create_hook_timeout`, `before_run_hook_failed`, `before_run_hook_timeout`) dans `Orchestrator::start` de `src/orchestrator.rs` (FR-005, FR-006, FR-007)

**Checkpoint**: Les deux hooks bloquants (`after_create` et `before_run`) fonctionnent et protègent la préparation et le démarrage de l’agent.

---

## Phase 5: User Story 3 - Exécuter `after_run` et `before_remove` sans bloquer la suite du traitement (Priority: P1)

**Goal**: Exécuter `after_run` après chaque tentative d’agent (quelle que soit l’issue, y compris annulation) et `before_remove` avant la suppression d’un workspace existant et vérifié, en journalisant les échecs/timeouts tout en laissant le traitement prévu se poursuivre.

**Independent Test**: Exécuter les tests ciblés de `tests/workspace.rs` et `tests/orchestration.rs` vérifiant l’exécution, la journalisation et la tolérance aux échecs/timeouts de `after_run` et `before_remove`, l’ordre `after_run` -> `before_remove` sur retrait terminal, et le rechargement à chaud de `hooks`.

### Tests for User Story 3

- [X] T011 [P] [US3] Mettre à jour les appels existants à `cleanup` en `cleanup(&ticket).await` et ajouter dans `tests/workspace.rs` les tests pour `after_run` (exécuté dans le workspace, échec/timeout journalisé et ignoré, lien symbolique/absent protégé) et `before_remove` (exécuté avant suppression, échec/timeout journalisé et ignoré avec suppression complète, non exécuté si workspace absent ou propriétaire invalide) (FR-008, FR-009, FR-010, FR-011, FR-012, FR-013, SC-001, SC-003, SC-004)
- [X] T012 [P] [US3] Ajouter dans `tests/orchestration.rs` les tests d’orchestration vérifiant : (a) `after_run` exécuté après succès, échec et retrait terminal (avant `before_remove`), avec échec/timeout de `after_run` laissant l’issue initiale se poursuivre ; (b) `before_remove` exécuté au nettoyage initial, à la réconciliation terminale et sur relance terminale, avec échec/timeout laissant la suppression aboutir ; (c) rechargement à chaud de `WORKFLOW.md` appliquant les nouveaux hooks et `hooks.timeout_ms` aux exécutions suivantes (FR-008, FR-009, FR-010, FR-011, FR-014, SC-001, SC-002, SC-003)

### Implementation for User Story 3

- [X] T013 [US3] Ajouter `Workspaces::run_after_run` (best-effort, non bloqué par annulation, vérifiant les invariants de sécurité) et passer `Workspaces::cleanup` en `async fn` exécutant `before_remove` (best-effort après vérification du chemin et du propriétaire, avant déplacement vers staging et suppression) dans `src/workspace.rs` (FR-008, FR-009, FR-010, FR-011)
- [X] T014 [US3] Appeler `workspace.run_after_run` après `run.await` dans `Orchestrator::start` et passer `Orchestrator::cleanup`, `can_start`, `dispatch` et `event` en `async` (utilisant `self.configured_workspaces(...)` pour appliquer les hooks rechargés) dans `src/orchestrator.rs` (FR-008, FR-009, FR-010, FR-011, FR-014)

**Checkpoint**: Les quatre hooks du cycle de vie, la temporisation, la journalisation et le rechargement à chaud sont complets et vérifiés.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, formatage, revue complète du diff et validation de la suite Cargo.

- [X] T015 [P] Documenter la section `hooks` (`after_create`, `before_run`, `after_run`, `before_remove`, `timeout_ms`) dans `README.md`
- [X] T016 Exécuter les vérifications de `specs/019-workspace-lifecycle-hooks/quickstart.md` (`cargo fmt --all -- --check` et la suite `cargo test`) et relire le diff au regard des critères d’acceptation de GH-6

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Aucune dépendance.
- **Phase 2 (Foundational)**: Dépend de Phase 1 — bloque les stories d’exécution (US2, US3) et prépare `Workspaces`.
- **Phase 3 (US1)**: Dépend de Phase 1 (T004/T005 peuvent démarrer dès Phase 1 ; T006 dépend de T003 et T005).
- **Phase 4 (US2)**: Dépend de Phase 2 et Phase 3 (T006).
- **Phase 5 (US3)**: Dépend de Phase 2 et Phase 3 (T006) ; les modifications dans `src/workspace.rs` et `src/orchestrator.rs` s’enchaînent séquentiellement après US2.
- **Phase 6 (Polish)**: Dépend de US1, US2 et US3.

### Parallel Opportunities

- T004 (`tests/workflow.rs`) peut être préparé en parallèle de T002/T003 (`src/adapters/mod.rs`, `src/workspace.rs`).
- T007 (`tests/workspace.rs`) et T008 (`tests/orchestration.rs`) peuvent être écrits en parallèle pour US2.
- T011 (`tests/workspace.rs`) et T012 (`tests/orchestration.rs`) peuvent être écrits en parallèle pour US3.
- T015 (`README.md`) peut être rédigé en parallèle des derniers tests.

### Implementation Strategy

1. Mettre en place la configuration `HooksSettings` (US1) et le moteur de hooks (Foundational).
2. Implémenter et tester les hooks bloquants `after_create` et `before_run` (US2).
3. Implémenter et tester les hooks non bloquants `after_run` et `before_remove`, le nettoyage asynchrone et le rechargement à chaud (US3).
4. Mettre à jour `README.md`, formater et exécuter toutes les vérifications Cargo avant commit et publication.
