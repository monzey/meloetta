---

description: "Liste des tâches d’implémentation pour GH-69 — Relance ciblée d’un ticket depuis le tableau de bord"
---

# Tasks: Relance ciblée d’un ticket depuis le tableau de bord (GH-69)

**Input**: Design documents from `/specs/GH-69-dashboard-ticket-retry/`
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/retry-api.md`, `quickstart.md`

**Tests**: Inclus conformément à la constitution (principe V) et aux critères d’acceptation du ticket (orchestrateur, endpoint HTTP, sûreté filesystem, frontend `dashboard/src/detail.test.js` et `dashboard/src/live.test.js`).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallélisable (fichiers distincts, aucune dépendance sur une tâche incomplète)
- **[Story]**: User Story couverte (`[US1]`, `[US2]`, `[US3]`)

## Phase 1: Setup (Préparation)

**Purpose**: Vérifier les prérequis de compilation et d’exécution des tests Rust et frontend.

- [X] T001 Vérifier la disponibilité de la chaîne Cargo et installer/vérifier les dépendances frontend (`dashboard/package.json`) sans ajouter de nouvelle dépendance

---

## Phase 2: Foundational (Prérequis bloquants)

**Purpose**: Mettre en place la suppression sûre du marqueur de remise locale et les structures de commande / projection partagées entre `src/dashboard.rs` et `src/orchestrator.rs`.

**⚠️ CRITICAL**: Doit être complété avant les User Stories.

- [X] T002 [P] Ajouter `Workspaces::clear_local_handoff(&self, ticket: &Ticket) -> io::Result<bool>` dans `src/workspace.rs` (vérification `no_symlinks` sur la copie, `.git/meloetta-owner` et `.git/meloetta-local-handoff`, vérification de propriété `owner == ticket.id`, refus de tout marqueur non fichier régulier, retour `Ok(false)` si absent et `Ok(true)` si supprimé)
- [X] T003 [P] Définir `OperatorCommand::Retry { identifier, clear_local_handoff, reply }` et `RetryCommandResult` (`Accepted { issue_id, issue_identifier, previous_state, cleared_local_handoff }`, `NotFound`, `AlreadyRunning`, `NotRetryable`, `Failed(String)`), étendre `Projection` avec `retryable: HashSet<String>`, `IssueDetail` avec `retryable: bool`, `lifecycle_step` avec `"operator_retry_requested"`, et ajouter le support du canal de commandes dans `Dashboard` / `DashboardState` dans `src/dashboard.rs`

**Checkpoint**: Fondation prête — les User Stories peuvent être implémentées.

---

## Phase 3: User Story 1 - Relancer un ticket bloqué ou en attente via l’API locale (Priority: P1) 🎯 MVP

**Goal**: Permettre de réarmer et relancer un ticket en échec définitif, en relance planifiée ou en remise locale via `POST /api/v1/{issue_identifier}/retry`, sans redémarrer Meloetta ni perturber les autres tentatives actives, avec réponses `202`, `409` et `404`.

**Independent Test**: Relancer un ticket bloqué, un ticket en relance planifiée et un ticket en remise locale via le routeur HTTP tout en gardant un second ticket actif ; vérifier les codes HTTP `202` / `409` / `404`, le journal `operator_retry_requested` et la poursuite de l’autre tentative.

### Implementation for User Story 1

- [X] T004 [US1] Remplacer `blocked: HashSet<String>` par `blocked: HashMap<String, BlockedTicket>` (échecs définitifs uniquement) et `handed_off: HashSet<String>` (`Outcome::HandedOff`), ajouter `local_handoffs: HashMap<String, LocalHandoffTicket>`, enrichir `cleanup_pending` avec `Ticket`, et publier l’ensemble autoritatif `retryable` dans `publish_dashboard` dans `src/orchestrator.rs`
- [X] T005 [US1] Relier le canal borné `mpsc::channel::<OperatorCommand>(64)` entre `enable_dashboard()` et la boucle `tokio::select!` de `Orchestrator::run()`, implémenter `handle_operator_command` (conflit `AlreadyRunning` sur `running`, avance d’échéance sur `pending`, levée de `blocked`/`cleanup_pending`, retrait du marqueur `.git/meloetta-local-handoff` sur `local_handoffs` et cas applicables, `NotRetryable` sur `handed_off`/autres états connus non relançables, `NotFound` sur inconnu, log structuré `event = "operator_retry_requested"`, enregistrement dashboard et mise en file immédiate `delay = 0` avec rechargement workflow) dans `src/orchestrator.rs`
- [X] T006 [US1] Exposer la route `POST /api/v1/{identifier}/retry` dans `DashboardState::router()` dans `src/dashboard.rs` (corps optionnel vide, `{}` ou `{"clear_local_handoff": bool}` borné à 1024 octets, `400` sur JSON invalide, `202 Accepted` avec `queued`/`issue_id`/`issue_identifier`/`previous_state`/`cleared_local_handoff`/`requested_at`, `404` `issue_not_found`, `409` `issue_already_running` ou `issue_not_retryable`, `500` `retry_failed`, `503` `orchestrator_unavailable`, en-tête `Cache-Control: no-store`, `405` automatique hors `POST`)

### Tests for User Story 1

- [X] T007 [P] [US1] Ajouter les tests unitaires `clear_local_handoff` (suppression nominale, marqueur absent, refus d’un lien symbolique, refus d’un mauvais propriétaire) dans `tests/workspace.rs`
- [X] T008 [P] [US1] Ajouter les tests HTTP de `POST /api/v1/{identifier}/retry` (`202`, `404`, `409` actif et non relançable, `400` corps invalide, `405` méthode non autorisée, `500`, `503`, exposition de `retryable` dans `GET /api/v1/{identifier}`) dans `src/dashboard.rs`
- [X] T009 [US1] Ajouter les tests d’orchestration pour la relance d’un ticket en échec définitif sans interrompre un autre ticket actif ni perdre les métriques, l’avance d’une relance planifiée, le réarmement d’une remise locale avec suppression de `.git/meloetta-local-handoff`, la journalisation `event = "operator_retry_requested"`, le `409` sur ticket actif et `404` sur inconnu dans `tests/orchestration.rs`

**Checkpoint**: User Story 1 fonctionnelle et testée de bout en bout.

---

## Phase 4: User Story 2 - Respecter l’éligibilité, les dépendances, les quotas, la concurrence et l’isolation locale (Priority: P1)

**Goal**: Garantir la protection same-origin / anti-DNS-rebinding sur `POST /api/v1/{issue_identifier}/retry` et vérifier que toute relance opérateur respecte l’éligibilité tracker, `blocked_by`, les quotas d’agents, `max_concurrent_agents` / `max_concurrent_agents_by_state` et le rechargement à chaud de `WORKFLOW.md`.

**Independent Test**: Vérifier le rejet `403` sur requêtes cross-origin/hôte non local, puis vérifier dans l’orchestrateur que les relances opérateur respectent `blocked_by`, le retrait de label, l’état terminal, la saturation des créneaux et la suspension de quota.

### Implementation for User Story 2

- [X] T010 [US2] Implémenter la vérification same-origin et loopback (`Host`, `Sec-Fetch-Site`, `Origin`, `Referer`) renvoyant `403 Forbidden` (`error.code = "forbidden_origin"`) avant toute lecture/mutation dans le handler `retry` de `src/dashboard.rs`
- [X] T011 [US2] Vérifier et finaliser dans `src/orchestrator.rs` le nettoyage des tables `blocked`, `handed_off`, `local_handoffs` et `cleanup_pending` lors d’un changement de portée workflow ou d’un démarrage/nettoyage, ainsi que la détection des copies remises localement au redémarrage dans `can_start()`

### Tests for User Story 2

- [X] T012 [P] [US2] Ajouter les tests unitaires same-origin / anti-CSRF / anti-DNS-rebinding (`Origin` croisé, `Origin: null`, port différent, `Sec-Fetch-Site: cross-site`, `Referer` croisé, `Host` non local rejetés en `403` ; `Origin` same-origin et appel local sans `Origin` acceptés) dans `src/dashboard.rs`
- [X] T013 [US2] Ajouter les tests d’orchestration vérifiant qu’une relance opérateur respecte l’inéligibilité tracker (label retiré, état fermé avec nettoyage, dépendance `blocked_by` active), la saturation `max_concurrent_agents` (sans interrompre les actifs), la suspension de quota d’agent et la prise en compte d’un `WORKFLOW.md` corrigé dans `tests/orchestration.rs`

**Checkpoint**: User Stories 1 et 2 vérifiées et durcies.

---

## Phase 5: User Story 3 - Déclencher la relance depuis le panneau Détails du tableau de bord (Priority: P2)

**Goal**: Afficher un bouton **Relancer** dans `TicketDetail.jsx` uniquement pour les états relançables (échec définitif, relance planifiée, remise locale), avec retour clair en cours / succès / erreur et sans bloquer le flux SSE.

**Independent Test**: Exécuter `npm --prefix dashboard test` pour valider le rendu SSR conditionnel, les messages de retour, l’appel `POST /api/v1/{id}/retry` et la continuité du flux SSE.

### Implementation for User Story 3

- [X] T014 [P] [US3] Ajouter `retryIssue(identifier, { postRetry })` dans `dashboard/src/live.js` et ajouter le libellé/motif `operator_retry_requested` dans `dashboard/src/labels.js`
- [X] T015 [US3] Implémenter `isRetryable(detail)`, `retryErrorMessage(result)`, le bouton **Relancer** conditionnel (désactivé avec `Relance en cours…` et `aria-busy="true"` pendant la soumission) et l’affichage du retour (`role="status"` / `role="alert"`) dans `dashboard/src/TicketDetail.jsx`
- [X] T016 [US3] Brancher l’état de relance par ticket (`retryState`, `handleRetry`, réinitialisation au changement/fermeture de ticket, rafraîchissement non bloquant sans toucher à `EventSource`) dans `dashboard/src/App.jsx` et ajouter les styles accessibles du bouton et des retours dans `dashboard/src/style.css`

### Tests for User Story 3

- [X] T017 [P] [US3] Ajouter les tests de `retryIssue` (`POST /api/v1/{identifier}/retry`, encodage d’identifiant, `202`, `409`, `404`, `403`, erreur réseau, indépendance vis-à-vis de `connectDashboard` SSE) dans `dashboard/src/live.test.js`
- [X] T018 [P] [US3] Ajouter les tests de `TicketDetail.jsx` (affichage du bouton **Relancer** pour `failed`, `retrying`, `local_handoff` ; absence pour `running`, `review_ready`, `published`, `withdrawn` ; rendu des états `submitting`, `success`, `error` ; cycle d’interaction du contrôleur de relance sans double soumission ni blocage SSE) dans `dashboard/src/detail.test.js`

**Checkpoint**: Toutes les User Stories sont implémentées et testées.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, compilation du bundle frontend et exécution de la suite de vérifications.

- [X] T019 [P] Mettre à jour `README.md` pour documenter la relance d’un ticket bloqué, en relance planifiée ou en remise locale depuis le panneau Détails du tableau de bord et via `POST /api/v1/{issue_identifier}/retry` (y compris la mise à jour du paragraphe sur la remise locale et les échecs définitifs)
- [X] T020 Reconstruire le tableau de bord (`npm --prefix dashboard test && npm --prefix dashboard run build`) et exécuter la suite de tests Cargo locale sans socket (`cargo test --locked --lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace`) ainsi que la relecture finale du diff

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Démarre immédiatement.
- **Phase 2 (Foundational)**: Dépend de Phase 1 ; bloque Phases 3, 4 et 5.
- **Phase 3 (US1)** et **Phase 4 (US2)**: Dépendent de Phase 2 ; US2 s’appuie sur la route et la boucle de commande posées par US1.
- **Phase 5 (US3)**: Dépend de Phase 2 (champ `retryable` et contrat `POST /api/v1/{id}/retry`) et peut être développée en parallèle des tests d’orchestration.
- **Phase 6 (Polish)**: Dépend de l’achèvement des Phases 3, 4 et 5.

### Parallel Opportunities

- `T002` (`src/workspace.rs`) et `T003` (`src/dashboard.rs`) sont parallélisables.
- `T007` (`tests/workspace.rs`), `T008` (`src/dashboard.rs`), `T014` (`dashboard/src/live.js`, `labels.js`) et `T019` (`README.md`) touchent des fichiers distincts.
- `T017` (`dashboard/src/live.test.js`) et `T018` (`dashboard/src/detail.test.js`) sont parallélisables.

### Implementation Strategy

1. Poser les primitives sûres (`clear_local_handoff`, `OperatorCommand`, `Projection.retryable`) en Phase 2.
2. Livrer l’orchestration et l’endpoint HTTP `POST /api/v1/{identifier}/retry` (US1) puis le durcissement same-origin et garde-fous d’ordonnancement (US2).
3. Livrer l’interface SolidJS dans `TicketDetail.jsx` / `App.jsx` / `live.js` (US3) puis documenter dans `README.md` et valider l’ensemble des tests.
