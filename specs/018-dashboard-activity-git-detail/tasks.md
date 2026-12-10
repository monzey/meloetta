---

description: "Plan d’exécution des tâches pour le fil d’activité en direct et le détail Git des tickets (GH-40)"
---

# Tasks: Fil d’activité en direct et détail Git des tickets

**Input**: Design documents from `/specs/018-dashboard-activity-git-detail/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/dashboard.md, quickstart.md

**Tests**: Inclus car exigés par les critères d’acceptation de GH-40 et le principe V de la constitution.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Peut être exécuté en parallèle (fichiers distincts, aucune dépendance sur une tâche incomplète)
- **[Story]**: Rattaché à une user story de `spec.md` (`[US1]`, `[US2]`, `[US3]`, `[US4]`)

---

## Phase 1: Setup (Vérification environnement)

**Purpose**: Vérifier les dépendances locales du tableau de bord avant les modifications.

- [X] T001 Vérifier ou installer les dépendances frontend verrouillées (`npm --prefix dashboard ci` si `dashboard/node_modules` est absent) pour permettre `npm --prefix dashboard test` et `npm --prefix dashboard run build`

---

## Phase 2: Foundational (Modèle d’activité et assainissement)

**Purpose**: Poser le modèle d’activité normalisé agnostique de l’agent et les fonctions d’assainissement partagées par toutes les stories.

**⚠️ CRITICAL**: Aucune user story ne doit commencer avant la fin de cette phase.

- [X] T002 Définir `ActivityKind` (`command` | `file` | `tool` | `message` | `thinking` | `lifecycle` sérialisé en `snake_case`), `ActivityStatus` (`running` | `completed` | `failed` sérialisé en `snake_case`), `ActivityStep` (`kind`, `summary` non vide <= 200 caractères Unicode, `status: Option<ActivityStatus>`, `at` RFC 3339 UTC), les constantes `MAX_ACTIVITY_SUMMARY_CHARS = 200` / `MAX_TURN_SUMMARY_CHARS = 2000`, les fonctions `sanitize_summary`, `sanitize_turn_summary`, `relative_path_summary` et enrichir `SessionEvent::Activity { key, step: Option<ActivityStep>, turn_summary: Option<String> }` (avec constructeurs `activity`, `activity_step`, `activity_summary`) dans `src/agent.rs`
- [X] T003 Mettre à jour les motifs `SessionEvent::Activity { .. }` existants pour compiler avec la nouvelle signature dans `src/adapters/codex.rs`, `src/adapters/antigravity.rs`, `src/adapters/grok.rs`, `src/orchestrator.rs`, `tests/codex_contract.rs`, `tests/antigravity_contract.rs`, `tests/grok_contract.rs` et `tests/orchestration.rs`
- [X] T004 Ajouter des tests unitaires d’assainissement (normalisation des blancs, troncature UTF-8 à 200 et 2 000 caractères, masquage des jetons/secrets/URLs avec identifiants, chemins relatifs uniquement sans exposition de chemins absolus hors copie) dans `src/agent.rs`

**Checkpoint**: Le modèle interne `ActivityStep` et l’assainissement sont compilés et testés.

---

## Phase 3: User Story 1 — Voir en direct le titre et l’action en cours sur chaque carte (P1) 🎯 MVP

**Goal**: Extraire les étapes d’activité normalisées dans Codex, Antigravity, Grok et la session de publication, propager `issue_title` et `current_activity` via l’orchestrateur et `/api/v1/state` + `/api/v1/events`, et les afficher en direct sur les cartes du tableau de bord.

**Independent Test**: Exécuter les contrats d’adaptateurs (`codex`, `antigravity`, `grok`), les tests d’orchestration/dashboard (`/api/v1/state`, `/api/v1/events`) et le rendu SSR des cartes SolidJS.

### Implementation for User Story 1

- [X] T005 [P] [US1] Extraire les étapes normalisées (`command`, `file`, `tool`, `thinking`, `message`) et le résumé de fin de tour depuis les notifications `app-server` (`item/started`, `item/completed`, `item/tool/call`, `codex/event/*`, `turn/completed`) sans jamais exposer les sorties brutes de commandes, diffs ou arguments bruts dans `src/adapters/codex.rs`
- [X] T006 [P] [US1] Extraire les étapes normalisées (`command`, `file`, `tool`, `thinking`, `message`, erreurs d’outil) et le résumé final depuis `stream-json` (`step_update` / `tool_info`, `result`) en réduisant tout appel `meloetta agent-tool` au nom d’outil public sans exposer de chemin de socket ni de sortie brute dans `src/adapters/antigravity.rs`
- [X] T007 [P] [US1] Extraire les étapes normalisées (`command`, `file`, `tool`, `thinking`, `message`, erreurs) et le résumé final depuis `stream-json` (`thinking`, `tool_call`, `assistant`, `result`, `error`) dans `src/adapters/grok.rs`
- [X] T008 [P] [US1] Émettre les étapes `ActivityKind::Tool` (`running`, puis `completed` ou `failed`) pour `github_publish`, `github_handoff` et `github_review_feedback` sans exposer leurs arguments ni réponses brutes dans `src/adapters/github/publish/session.rs`
- [X] T009 [US1] Enrichir `Issue` avec `issue_title: String`, `current_activity: Option<ActivityStep>`, le tampon circulaire `activity: VecDeque<ActivityStep>` borné à `MAX_ACTIVITY_STEPS = 50` (avec déduplication consécutive sur `(kind, summary, status)`), `last_turn_summary: Option<String>` (<= 2 000 caractères) et enregistrer les étapes clés `ActivityKind::Lifecycle` (lancement, bascule d’agent, démarrage/fin de tour, PR observée, CI observée, relance, échec, remise) sans écraser `current_activity` sur `metrics_updated` dans `src/dashboard.rs`
- [X] T010 [US1] Propager `issue_title` (y compris sur `refresh_running`), les `ActivityStep`, les `turn_summary`, les transitions de bascule d’agent et le `Workspaces` associé au ticket depuis `src/orchestrator.rs` vers `src/dashboard.rs`
- [X] T011 [US1] Afficher `issue_title` aux côtés de `issue_identifier` sur toutes les cartes (tentatives actives, relances, derniers résultats) et afficher `current_activity` (libellé de catégorie + résumé + statut/horodatage) sur la carte active en direct dans `dashboard/src/App.jsx` et `dashboard/src/style.css`

### Tests for User Story 1

- [X] T012 [P] [US1] Ajouter un scénario d’activité Codex (`commandExecution`, `fileChange`, `mcpToolCall`, `agentMessage`, masquage de secrets et exclusion des sorties brutes) dans `tests/fixtures/fake_app_server.sh` et `tests/codex_contract.rs`
- [X] T013 [P] [US1] Ajouter un scénario d’activité Antigravity (`step_update` / `tool_info` commande, fichier, outil, erreur, `meloetta agent-tool`, et `result` avec résumé final) dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs`
- [X] T014 [P] [US1] Ajouter un scénario d’activité Grok (`thinking`, `tool_call` shell/read/function, `assistant`, `result`) dans `tests/fixtures/fake_grok.sh` et `tests/grok_contract.rs`
- [X] T015 [US1] Ajouter des tests de projection live (`/api/v1/state` et `/api/v1/events`) couvrant `issue_title`, `current_activity`, le bornage à 50 étapes, la déduplication consécutive, les étapes de cycle de vie (dont bascule d’agent) et la non-fuite de secrets dans `src/dashboard.rs` et `tests/orchestration.rs`
- [X] T016 [US1] Mettre à jour et étendre les tests SSR SolidJS pour vérifier `issue_title` sur toutes les cartes et `current_activity` sur la carte active dans `dashboard/src/metrics.test.js`

**Checkpoint**: US1 fonctionne et est vérifiable de bout en bout (adaptateurs -> orchestrateur -> SSE -> cartes SolidJS).

---

## Phase 4: User Story 2 — Consulter la vue détail d’un ticket avec timeline et résumé de tour (P1)

**Goal**: Exposer `activity` (borné à 50), `last_turn_summary` et les métadonnées complètes dans `GET /api/v1/{identifier}`, et offrir une vue détail interactive dans le tableau de bord SolidJS rafraîchie sur chaque événement SSE.

**Independent Test**: Interroger `GET /api/v1/{identifier}` (ticket connu et inconnu), tester `fetchIssueDetail` + rafraîchissement SSE dans `live.test.js`, et tester le rendu SSR de `TicketDetail.jsx`.

### Implementation for User Story 2

- [X] T017 [US2] Enrichir `IssueDetail` sur `GET /api/v1/{identifier}` avec `activity` (tranche ordonnée du plus ancien au plus récent, max 50 étapes) et `last_turn_summary` (`Option<String>`) tout en préservant les champs existants et la réponse 404 JSON pour un ticket inconnu dans `src/dashboard.rs`
- [X] T018 [P] [US2] Ajouter `fetchIssueDetail(identifier, { fetchDetail, signal })` dans `dashboard/src/live.js` pour interroger `GET /api/v1/{encodeURIComponent(identifier)}` et distinguer succès, 404 et erreur réseau
- [X] T019 [US2] Créer le composant `TicketDetail` affichant l’en-tête du ticket (`issue_identifier`, `issue_title`, lien GitHub, lien PR, état CI, lien du run CI, commit PR), l’état courant de la tentative ou de la relance planifiée, le dernier compte rendu de fin de tour (`last_turn_summary`), la section aperçu Git (prête pour US3) et la timeline d’activité en direct (avec fermeture au bouton et touche `Escape`) dans `dashboard/src/TicketDetail.jsx`
- [X] T020 [US2] Intégrer l’ouverture/fermeture au clavier du panneau `TicketDetail` sur chaque carte et son rafraîchissement non bloquant à chaque événement SSE `state` (avec `AbortController` et prévention des courses) dans `dashboard/src/App.jsx` et `dashboard/src/style.css`

### Tests for User Story 2

- [X] T021 [P] [US2] Ajouter des tests HTTP sur `GET /api/v1/{identifier}` vérifiant la timeline bornée (50 dernières étapes après > 50 ajouts), `last_turn_summary` tronqué à 2 000 caractères et le 404 JSON dans `src/dashboard.rs`
- [X] T022 [P] [US2] Ajouter des tests de `fetchIssueDetail` (succès, 404, encodage d’identifiant) dans `dashboard/src/live.test.js`
- [X] T023 [US2] Créer `dashboard/src/detail.test.js` pour tester le rendu SSR de `TicketDetail` (en-tête complet, PR/CI, tentative active, relance planifiée, résumé de fin de tour présent/absent, timeline d’activité présent/vide) et les déclencheurs d’ouverture dans `SnapshotView`

**Checkpoint**: US2 permet d’ouvrir la vue détail de tout ticket, consulter sa timeline et son résumé de tour en direct, et refermer proprement.

---

## Phase 5: User Story 3 — Inspecter l’aperçu Git en lecture seule de la copie de travail (P2)

**Goal**: Calculer à la demande l’aperçu Git en lecture seule et isolé de la copie du ticket pour `GET /api/v1/{identifier}`, renvoyer `null` sans erreur si la copie est absente/en préparation/nettoyée, et afficher branche, commits locaux et fichiers touchés dans `TicketDetail.jsx`.

**Independent Test**: Tester `Workspaces::git_overview` sur un dépôt temporaire (branche, commits en avance, fichiers modifiés/ajoutés/supprimés/non suivis, `HEAD` détaché, troncature aux bornes 20/50, copie absente ou nettoyée, lien symbolique rejeté), vérifier le champ `git` dans `GET /api/v1/{identifier}` et son rendu dans `dashboard/src/detail.test.js`.

### Implementation for User Story 3

- [X] T024 [US3] Implémenter `GitCommit`, `GitFileChange`, `GitOverview`, `MAX_GIT_COMMITS = 20`, `MAX_GIT_FILES = 50` et `Workspaces::git_overview(&self, issue_id: &str, issue_identifier: &str) -> Option<GitOverview>` (vérification de propriété `.git/meloetta-owner`, absence de liens symboliques et de nettoyage en cours, environnement Git isolé `env_clear()` + `PATH`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `--git-dir=.git`, `--work-tree=.`, `-c core.hooksPath=/dev/null`, `-c core.fsmonitor=false`, délai global 3 s, chemins strictement relatifs) dans `src/workspace.rs`
- [X] T025 [US3] Attacher la référence interne `Option<Workspaces>` aux tickets dans `src/dashboard.rs` (renseignée depuis `src/orchestrator.rs`, jamais sérialisée) et calculer `git: Option<GitOverview>` de façon asynchrone à la demande dans le handler `GET /api/v1/{identifier}` de `src/dashboard.rs` (renvoyant `git: null` avec HTTP 200 si la copie est absente, en préparation ou nettoyée)
- [X] T026 [US3] Finaliser le rendu de l’aperçu Git dans `dashboard/src/TicketDetail.jsx` et `dashboard/src/style.css` : branche courante (ou `HEAD détaché`), SHA court/complet, référence de base, commits locaux en avance (avec mention de troncature si `commits_ahead_total > commits_ahead.length`), fichiers touchés avec badges de statut et `+add/-del` (avec mention de troncature si `files_total > files.length` ou « Copie propre »), et état indisponible lisible quand `git` vaut `null`

### Tests for User Story 3

- [X] T027 [P] [US3] Ajouter des tests de `Workspaces::git_overview` couvrant branche, SHA court/complet, commits locaux en avance sur `origin/HEAD`, fichiers modifiés/ajoutés/supprimés/non suivis (chemins relatifs uniquement), `HEAD` détaché, bornage à 20 commits et 50 fichiers, copie absente, copie nettoyée, nettoyage en attente et rejet des liens symboliques/mauvais propriétaire dans `tests/workspace.rs`
- [X] T028 [P] [US3] Ajouter des tests d’intégration de `GET /api/v1/{identifier}` vérifiant `git` peuplé pour une copie existante et `git: null` (HTTP 200) lorsque la copie n’existe pas ou a été nettoyée dans `src/dashboard.rs` et `tests/orchestration.rs`
- [X] T029 [US3] Étendre `dashboard/src/detail.test.js` pour couvrir le rendu de l’aperçu Git présent (branche, commits, fichiers, troncature), `HEAD` détaché, copie propre et `git: null`

**Checkpoint**: US3 expose et affiche l’aperçu Git en lecture seule de façon sûre et résiliente.

---

## Phase 6: User Story 4 — Consulter un contrat d’API et une documentation à jour (P3)

**Goal**: Mettre à jour le contrat d’API et `README.md` pour documenter le fil d’activité en direct, le titre des tickets, la vue détail et l’aperçu Git.

**Independent Test**: Relire `README.md` et les contrats du tableau de bord face aux champs réellement sérialisés et rendus.

### Implementation for User Story 4

- [X] T030 [P] [US4] Mettre à jour la section « Consulter le tableau de bord local » dans `README.md` pour présenter l’affichage des titres, le fil d’activité en direct, la vue détail des tickets (timeline, compte rendu de fin de tour, aperçu Git en lecture seule) et le lien vers `specs/018-dashboard-activity-git-detail/contracts/dashboard.md`
- [X] T031 [P] [US4] Vérifier la cohérence finale de `specs/018-dashboard-activity-git-detail/contracts/dashboard.md` avec les champs réellement exposés par `src/dashboard.rs` et `src/workspace.rs`

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Construire les assets embarqués, exécuter l’ensemble des vérifications et auditer la sécurité et la propreté du diff.

- [X] T032 Reconstruire le tableau de bord embarqué (`npm --prefix dashboard run build`) et exécuter les tests frontend (`npm --prefix dashboard test`)
- [X] T033 Exécuter la suite Rust (`cargo test --locked`, en excluant uniquement `--test github_contract` si le socket TCP local est bloqué) et `cargo clippy` / `cargo fmt --check` si disponibles
- [X] T034 Relire le diff complet par rapport aux critères d’acceptation de GH-40, à `spec.md`, `plan.md` et `tasks.md`, et vérifier qu’aucun secret ou payload brut ne fuite

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)** -> **Phase 2 (Foundational)** : bloquant pour toutes les stories.
- **Phase 3 (US1)** : dépend de Phase 2 (fournit le modèle d’activité, l’extraction dans les adaptateurs et la mise à jour du dashboard).
- **Phase 4 (US2)** : dépend de Phase 3 (`Dashboard` stocke déjà la timeline et `last_turn_summary`).
- **Phase 5 (US3)** : `Workspaces::git_overview` (T024, T027) peut être développé en parallèle de US2, puis branché dans `src/dashboard.rs` et `dashboard/src/TicketDetail.jsx` (T025, T026).
- **Phase 6 (US4)** : peut démarrer dès que le contrat final est stabilisé.
- **Phase 7 (Polish)** : dépend de toutes les phases précédentes.

### Parallel Opportunities

- Dans US1 : T005 (`codex.rs`), T006 (`antigravity.rs`), T007 (`grok.rs`) et T008 (`publish/session.rs`) sont indépendants et parallélisables.
- Dans les tests US1 : T012, T013 et T014 touchent des fichiers de tests et fixtures distincts.
- Dans US2/US3 : T018 (`live.js`), T024 (`workspace.rs`) et T027 (`tests/workspace.rs`) peuvent avancer en parallèle.

## Implementation Strategy

1. **MVP (Phase 1 + Phase 2 + US1)** : titre et fil d’activité en direct dans les adaptateurs et sur les cartes du tableau de bord.
2. **Incrément 2 (US2)** : route `GET /api/v1/{identifier}` enrichie + panneau détail SolidJS avec timeline et résumé de fin de tour rafraîchis en direct.
3. **Incrément 3 (US3)** : aperçu Git en lecture seule isolé dans `workspace.rs`, branché dans `GET /api/v1/{identifier}` et affiché dans `TicketDetail.jsx`.
4. **Finalisation (US4 + Phase 7)** : documentation, build Vite embarqué, tests complets et revue du diff.
