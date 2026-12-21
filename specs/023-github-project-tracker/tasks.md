---

description: "Task list for GitHub Projects tracker adapter implementation"
---

# Tasks: Adaptateur tracker GitHub Projects

**Input**: Design documents from `/specs/023-github-project-tracker/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/github-project-adapter.md](contracts/github-project-adapter.md), [quickstart.md](quickstart.md)

**Tests**: Inclus pour chaque user story conformément au Principe V de [.specify/memory/constitution.md](../../.specify/memory/constitution.md) (*Validation des comportements*).

**Organization**: Tâches regroupées par user story (P1 → P2) pour permettre une implémentation et une validation indépendantes.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallélisable (fichiers différents, aucune dépendance sur une tâche incomplète)
- **[Story]**: User story couverte (`[US1]`, `[US2]`, `[US3]`, `[US4]`)
- Chemins exacts depuis la racine du dépôt

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Vérifier la ligne de base existante et préparer le découpage modulaire dans `src/adapters/github/`.

- [X] T001 Vérifier la compilation et la suite de tests existante avant toute modification avec `cargo test --locked` depuis la racine du dépôt
- [X] T002 Rendre réutilisables en `pub(crate)` les helpers HTTP, rate-limit et normalisation des dépendances REST (`http_client`, `rate_limit_delay`, `Dependency`, lecture `blocked_by`) dans `src/adapters/github.rs`
- [X] T003 Créer le squelette du module `pub mod project;` dans `src/adapters/github.rs` et le fichier `src/adapters/github/project.rs` avec une structure `GitHubProject` et une implémentation stub compilable de `Tracker` afin que le checkpoint de Phase 2 compile et passe `cargo test --locked`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Découpler la configuration tracker, l’identité de périmètre (`scope` vs `issue_repository`) et le dispatch multi-tracker afin que toutes les user stories puissent s’appuyer sur une fondation propre sans régression sur `kind: github`.

**⚠️ CRITICAL**: Aucune user story ne peut démarrer tant que cette phase n’est pas terminée.

- [X] T004 Introduire `TrackerKind` (`github` | `github_project`), `OwnerType` (`user` | `organization`) et `TrackerProvider` (préservant les clés inconnues dans `extra`) dans `src/workflow.rs` avec séparation `tracker.scope()` (`owner/repo` vs `github_project:<owner>/<project_number>/<repository>`) et `tracker.issue_repository()` (`owner/repo`)
- [X] T005 Mettre à jour la validation de `TrackerSettings` dans `src/workflow.rs` : `kind: github` conserve `[open]`/`[closed]` et `required_labels` non vide ; `kind: github_project` exige `owner` (segment GitHub valide), `project_number >= 1`, `repository` (`owner/repo`), `token` (`$VAR`), `active_states` non vide, `terminal_states` non vide et disjoint d’`active_states`, `status_field` optionnel (défaut `"Status"`, non blanc sur une ligne), `priority_field` optionnel (non blanc sur une ligne), `priority_values` optionnel (clés non blanches trim+lowercase, valeurs dans `1..=4`), et autorise `required_labels: []`
- [X] T006 Étendre `GitHubReviewSettings` (`label: Option<String>`, `status: Option<String>`, `workflow: String`) et `GitHubBlockedSettings` (`label: Option<String>`, `status: Option<String>`, `comment: bool`) dans `src/workflow.rs` avec validation croisée stricte : `github` exige `review.label` et rejette `review.status`/`blocked.status` ; `github_project` exige `review.status` (non blanc, sur une ligne, absent d’`active_states` et `terminal_states`), autorise `blocked.status` (non blanc, sur une ligne, absent d’`active_states` et `terminal_states`) et rejette `review.label`/`blocked.label`
- [X] T007 Introduire l’enum `WorkflowTracker` (`GitHub(GitHub)` | `GitHubProject(GitHubProject)`) implémentant `Tracker` dans `src/adapters/mod.rs` et basculer `Orchestrator<GitHub, WorkflowAgents>` vers `Orchestrator<WorkflowTracker, WorkflowAgents>` dans `src/main.rs` en passant `tracker.issue_repository()` à `Publisher`
- [X] T008 Ajouter le helper `ticket_issue_id(ticket)` (lisant `native_ref["issue_id"]` avec repli sur `ticket.id`) dans `src/adapters/github/publish.rs` et l’utiliser dans les vérifications d’issue de `src/adapters/github/publish/review.rs` et `src/adapters/github/publish/blocked.rs`
- [X] T009 [P] Ajouter les tests unitaires de validation de configuration (`github` inchangé, `github_project` valide et tous les cas invalides d’états, `priority_values`, `review.status`/`label`, `blocked.status`/`label`) dans `src/workflow.rs`

**Checkpoint**: `cargo test --locked` passe à 100 % avec tous les tests historiques `kind: github` et les nouveaux tests de configuration `kind: github_project`.

---

## Phase 3: User Story 1 - Piloter un workflow depuis un tableau GitHub Projects (Priority: P1) 🎯 MVP

**Goal**: Permettre de lire, filtrer, normaliser, trier par priorité et réconcilier des issues d’un dépôt cible depuis un tableau GitHub Projects v2 (utilisateur ou organisation) tout en ignorant brouillons, PRs, items archivés et issues d’autres dépôts.

**Independent Test**: Démarrer un `GitHubProject` contre un serveur GraphQL local contenant des issues du dépôt cible dans plusieurs colonnes, des brouillons, des PRs et des issues d’un autre dépôt ; vérifier le filtrage, la normalisation `Ticket` (`id = PVTI_...`, `identifier = GH-N`, `priority` 1..4, `native_ref`), le tri, `refresh` (changement de colonne, retrait/archivage) et l’absence de régression sur `kind: github`.

### Tests for User Story 1

- [X] T010 [P] [US1] Écrire les tests contractuels de `GitHubProject::issues_by_states` (résolution auto `organization`/`user`, pagination multi-pages, boucle/curseur vide, filtrage brouillons/PRs/archivés/autres dépôts, normalisation `Ticket` + `native_ref`, mapping `Priority` par défaut et surchargé, issues fermées en colonne active avec `dispatchable = false`) dans `src/adapters/github/project.rs`
- [X] T011 [P] [US1] Écrire les tests contractuels de `GitHubProject::refresh` et `issue_by_identifier` (changement de colonne, retrait du tableau retournant `Ok(None)`, archivage retournant `Ok(None)`, `can_refresh` vérifiant `native_ref` et `ticket.id`) dans `src/adapters/github/project.rs`

### Implementation for User Story 1

- [X] T012 [US1] Implémenter la structure `GitHubProject` (`new`, `with_api`, client HTTP sérialisé avec timeout 10 s et gestion des quotas primaires/secondaires GraphQL) dans `src/adapters/github/project.rs`
- [X] T013 [US1] Implémenter la requête GraphQL de métadonnées projet et la pagination curseur `projectV2.items(first: 100, after: $cursor)` avec résolution `organization`/`user` (`owner_type` explicite ou auto) et détection d’erreur `GitHub Project not found` / `status field not found` / boucle de curseur dans `src/adapters/github/project.rs`
- [X] T014 [US1] Implémenter la normalisation des items en `Ticket` (`id = PVTI_...`, `identifier = GH-<number>`, `state` depuis `status_field`, `priority` depuis `priority_field` avec table par défaut `P0`/`Urgent`/`1`→1 .. `P3`/`Low`/`4`→4 + surcharge `priority_values`, `native_ref` complet, `dispatchable = false` si issue non ouverte) dans `src/adapters/github/project.rs`
- [X] T015 [US1] Implémenter `Tracker::refresh`, `Tracker::can_refresh` et `Tracker::issue_by_identifier` sur `GitHubProject` via `node(id: $itemId)` avec omission propre (`Ok(None)`) si l’item est absent, archivé ou hors projet/dépôt dans `src/adapters/github/project.rs`
- [X] T016 [US1] Brancher l’instanciation de `WorkflowTracker::GitHubProject` dans `configure_with_credentials` de `src/main.rs` et mettre à jour la détection de rechargement dans `src/orchestrator.rs` pour exiger un redémarrage si `owner`, `owner_type`, `project_number`, `repository`, `status_field`, `priority_field` ou `priority_values` changent (tout en rechargeant à chaud `active_states`, `terminal_states`, `required_labels`, `review.status` et `blocked.status`)

**Checkpoint**: User Story 1 fonctionne de bout en bout et `cargo test --locked` passe (MVP lecture/orchestration sur GitHub Projects opérationnel).

---

## Phase 4: User Story 2 - Remettre en revue et signaler un blocage via la colonne Status (Priority: P1)

**Goal**: Permettre à `github_handoff` de passer la PR prête et de déplacer la carte vers `review.status` (idempotent au rejeu), et à `report_blocked` de déplacer la carte vers `blocked.status` (+ commentaire optionnel), sans jamais effectuer de transition au démarrage d’une tentative.

**Independent Test**: Exécuter `github_handoff` et `report_blocked` contre un serveur local simulant REST + GraphQL ; vérifier la transition `updateProjectV2ItemFieldValue`, l’idempotence quand la PR est déjà prête ou la carte déjà dans la colonne cible, la gestion d’une option de colonne introuvable, et la reprise lorsque la carte revient dans une colonne active.

### Tests for User Story 2

- [X] T017 [P] [US2] Écrire les tests d’intégration de `github_handoff` sur `github_project` (PR prête + mutation `Status -> review.status`, rejeu idempotent après échec de mutation ou colonne déjà appliquée, rejet si option de colonne introuvable, vérification `native_ref.issue_id`) dans `src/adapters/github/publish/tests.rs`
- [X] T018 [P] [US2] Écrire les tests d’intégration de `report_blocked` sur `github_project` (mutation `Status -> blocked.status`, idempotence si déjà en colonne `Blocked`, publication du commentaire si `blocked.comment = true`, absence d’appel `Issues: Write` si `blocked.comment = false`) dans `src/adapters/github/publish/tests.rs`

### Implementation for User Story 2

- [X] T019 [US2] Implémenter le helper GraphQL `update_project_item_status(&self, ticket: &Ticket, target_status: &str)` dans `src/adapters/github/publish.rs` (lecture `node(id: $projectId)` + `node(id: $itemId)`, résolution de `optionId` insensible à la casse sur `status_field_id`, court-circuit idempotent si déjà sur la colonne cible, mutation `updateProjectV2ItemFieldValue` et vérification de `projectV2Item.id`)
- [X] T020 [US2] Adapter `github_handoff` et le suivi de revue (`ready_reviews` / `review_enabled`) dans `src/adapters/github/publish/review.rs` pour vérifier l’issue ouverte + l’item du projet non archivé/non terminal (au lieu de `review.label`) et exécuter `update_project_item_status` lorsque `review.status` est configuré (tout en conservant le retrait de `review.label` lorsque `review.label` est configuré)
- [X] T021 [US2] Adapter `report_blocked` dans `src/adapters/github/publish/blocked.rs` pour exécuter `update_project_item_status` lorsque `blocked.status` est configuré (et conserver l’ajout de `blocked.label` sur `kind: github`), tout en préservant la publication du commentaire optionnel
- [X] T022 [US2] Vérifier dans `src/orchestrator.rs` que l’exclusion par label bloqué ne s’applique que si `blocked.label` est configuré et qu’aucune transition automatique de colonne n’est déclenchée au démarrage d’une tentative

**Checkpoint**: User Stories 1 et 2 fonctionnent ensemble ; le cycle complet sondage → tentative → PR/CI → `In Review` (ou `Blocked`) → reprise après retour humain en colonne active est validé.

---

## Phase 5: User Story 3 - Partager un tableau GitHub Projects entre plusieurs workflows (Priority: P2)

**Goal**: Permettre à une seule instance Meloetta de faire tourner simultanément plusieurs workflows partageant le même tableau GitHub Projects (sur des dépôts distincts) ainsi que des workflows `github` et `github_project` mixtes, avec reprise après redémarrage.

**Independent Test**: Charger deux workflows pointant sur le même tableau GitHub Projects avec deux dépôts différents (et un couple `github` + `github_project`) ; vérifier l’absence de collision sur `GH-42`, la détection d’ambiguïté si deux workflows partagent tableau + dépôt sans labels distincts, et la restauration depuis `.meloetta-recovery-*.json`.

### Tests for User Story 3

- [X] T023 [P] [US3] Ajouter un test multi-workflows dans `src/main.rs` vérifiant la coexistence d’un workflow `github` et d’un workflow `github_project` dans la même instance, deux workflows `github_project` partageant le même tableau sur deux dépôts distincts (`GH-42` en parallèle sans ambiguïté), ainsi que le retrait du jeton `tracker.provider.token` de l’environnement des agents/hooks et sa rédaction dans `SecretRedactor`
- [X] T024 [P] [US3] Ajouter un test d’ambiguïté, de rechargement à chaud (états/colonnes rechargés vs changement de `project_number`/`status_field` exigeant redémarrage) et de reprise après redémarrage dans `src/orchestrator.rs` vérifiant la détection d’ambiguïté pour deux workflows partageant même tableau + même dépôt et la reprise d’un ticket `PVTI_...` restauré depuis `.meloetta-recovery-*.json`

### Implementation for User Story 3

- [X] T025 [US3] Vérifier et ajuster la coordination multi-workflows (`src/orchestrator/coordination.rs`) et le calcul des clés de reprise/observabilité (`src/orchestrator/recovery.rs`, `src/orchestrator/observability.rs`) pour garantir l’isolation par `tracker.scope()` et la persistance/restauration complète de `native_ref` pour `github_project`

**Checkpoint**: User Story 3 validée : un tableau central multi-dépôts pilote plusieurs workflows sans collision et survit au redémarrage.

---

## Phase 6: User Story 4 - Appliquer les dépendances, les plafonds par état et la sécurité des accès (Priority: P2)

**Goal**: Assurer la parité complète avec le profil GitHub Issues sur les dépendances natives `blocked_by`, les plafonds par colonne (`max_concurrent_agents_by_state`), la rédaction/filtrage des secrets et les diagnostics Symphony §11.4.

**Independent Test**: Vérifier qu’une issue bloquée par une dépendance ouverte reste `dispatchable = false` jusqu’à fermeture du bloqueur, que deux colonnes actives appliquent chacune leur plafond `max_concurrent_agents_by_state`, et que les jetons `tracker.provider.token` et `MELOETTA_GITHUB_PUBLISH_TOKEN` sont absents de l’environnement des agents et hooks.

### Tests for User Story 4

- [X] T026 [P] [US4] Ajouter les tests de dépendances `blocked_by` sur `GitHubProject` (bloqueur ouvert → `dispatchable = false`, bloqueur fermé → `dispatchable = true`, repli `501` sur première page, erreur `404` / `501` sur page suivante) dans `src/adapters/github/project.rs`
- [X] T027 [P] [US4] Ajouter un test d’orchestration multi-états dans `src/orchestrator.rs` vérifiant `max_concurrent_agents_by_state` distinct sur deux colonnes actives (ex. `{todo: 1, "in progress": 2}`) et l’isolation des variables de jetons

### Implementation for User Story 4

- [X] T028 [US4] Brancher la lecture REST des dépendances `blocked_by` (réutilisant les helpers de `src/adapters/github.rs`) dans `GitHubProject::issues_by_states` et `GitHubProject::refresh` uniquement pour les issues actives ouvertes satisfaisant `routing.required_labels` dans `src/adapters/github/project.rs`
- [X] T029 [US4] Auditer et harmoniser tous les messages d’erreur de `src/adapters/github/project.rs`, `src/workflow.rs` et `src/adapters/github/publish*.rs` avec le tableau de diagnostics Symphony §11.4 dans `specs/023-github-project-tracker/contracts/github-project-adapter.md`

**Checkpoint**: Toutes les user stories (US1 à US4) sont implémentées et testées.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Documentation officielle du profil d’adaptateur, mise à jour du README et validation complète de la suite.

- [X] T030 [P] Rédiger le profil documentaire complet de l’adaptateur (configuration, permissions minimales, normalisation `Status`/`Priority`/`native_ref`, transitions `review.status`/`blocked.status`, pagination/quotas et diagnostics Symphony §11.4) dans `docs/github-project-adapter-profile.md`
- [X] T031 [P] Mettre à jour `README.md` (section de configuration du tracker GitHub Projects, exemple multi-workflows sur tableau central et lien vers `docs/github-project-adapter-profile.md`), les notes de profil §5.3.1 dans `SPEC.md` et ajouter une mention croisée dans `docs/github-adapter-profile.md`
- [X] T032 Exécuter la validation complète (`cargo fmt --check`, `cargo clippy --all-targets --locked` si disponible, `cargo test --locked`) et vérifier tous les scénarios de `specs/023-github-project-tracker/quickstart.md`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)** : démarre immédiatement.
- **Phase 2 (Foundational)** : dépend de Phase 1 — **BLOQUE** toutes les user stories (T004 → T005 → T006 → T007/T008 ; T009 parallélisable dès T006).
- **Phase 3 (US1, P1)** : dépend de Phase 2.
- **Phase 4 (US2, P1)** : dépend de Phase 2 et s’appuie sur le format `native_ref` de US1 (T014).
- **Phase 5 (US3, P2)** : dépend de US1 (T016).
- **Phase 6 (US4, P2)** : dépend de US1 (T014/T015) ; peut tourner en parallèle de US2 et US3.
- **Phase 7 (Polish)** : dépend de la fin de US1 à US4.

### Parallel Opportunities

- **Phase 2** : T008 (`publish*.rs`) et T009 (tests `workflow.rs`) peuvent avancer en parallèle une fois T006 posé.
- **US1** : T010 et T011 (tests contractuels) peuvent être écrits en parallèle avant T012–T015.
- **US2** : T017 et T018 (tests `publish/tests.rs`) en parallèle ; T020 (`review.rs`) et T021 (`blocked.rs`) en parallèle après T019.
- **US3 & US4** : US3 (T023–T025) et US4 (T026–T029) sont indépendantes l’une de l’autre une fois US1 terminé.
- **Phase 7** : T030 (`docs/github-project-adapter-profile.md`) et T031 (`README.md` + `docs/github-adapter-profile.md`) en parallèle.

---

## Implementation Strategy

### MVP First (Phase 1 + Phase 2 + US1)

1. Compléter Phase 1 et Phase 2 → fondation multi-tracker propre, 100 % rétrocompatible sur `kind: github`.
2. Compléter Phase 3 (US1) → Meloetta peut lire, filtrer, prioriser et réconcilier un tableau GitHub Projects v2 en lecture seule.
3. **Checkpoint MVP** : exécuter `cargo test --locked`.

### Incremental Delivery

1. Ajouter **US2** → boucle complète avec PR + CI + déplacement vers `In Review` / `Blocked`.
2. Ajouter **US3** → tableau central partagé entre plusieurs workflows + reprise après redémarrage.
3. Ajouter **US4** → parité `blocked_by`, plafonds par colonne et audit diagnostics/sécurité.
4. Clôturer avec **Phase 7** → profil documentaire, `README.md` et validation finale.
