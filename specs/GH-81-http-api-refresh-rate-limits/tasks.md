---

description: "Liste des tâches d’implémentation pour GH-81 (Conformité API HTTP Symphony §13.7.2)"
---

# Tasks: Conformité API HTTP Symphony §13.7.2 (`POST /api/v1/refresh` et `rate_limits`) (GH-81)

**Input**: Design documents from `/specs/GH-81-http-api-refresh-rate-limits/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/http-api.md`, `quickstart.md`

**Tests**: Inclus dans chaque user story (Constitution V — Validation des comportements et critères d’acceptation du ticket GH-81).

**Organization**: Tâches organisées par phase et par User Story afin que chaque incrément soit testable indépendamment.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Exécutable en parallèle (fichiers distincts, aucune dépendance sur une tâche incomplète)
- **[Story]**: User Story associée (`[US1]`, `[US2]`, `[US3]`)

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Vérifier les prérequis de compilation et exposer la primitive partagée d’assainissement des secrets.

- [X] T001 Exposer `redact_secrets` en visibilité `pub(crate)` dans `src/agent.rs` afin que l’assainissement des chaînes de `rate_limits` réutilise la même logique de caviardage que le fil d’activité (`SPEC.md` §15.3)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Mettre en place les structures de commande et de projection partagées entre `src/dashboard.rs` et `src/orchestrator.rs`.

- [X] T002 Étendre `OperatorCommand` avec `Refresh(RefreshGuard)` et ajouter `refresh_pending: Arc<AtomicBool>` dans `DashboardState` (`Dashboard::with_commands`) avec libération RAII dans `Drop for RefreshGuard` dans `src/dashboard.rs`
- [X] T003 Mettre à jour `Projection` (ajout de `rate_limits: Option<serde_json::Map<String, serde_json::Value>>`), `Active` (ajout de `state: String` et `session_id: Option<String>`) et la signature `Dashboard::publish(...)` dans `src/dashboard.rs`, et adapter l’appel dans `Orchestrator::publish_dashboard()` dans `src/orchestrator.rs`

**Checkpoint**: Le socle de commandes et de projections compile et permet de développer indépendamment US1, US2 et US3.

---

## Phase 3: User Story 1 - Déclencher immédiatement un cycle `reconcile` + `poll` via `POST /api/v1/refresh` (Priority: P1) 🎯 MVP

**Goal**: Fournir l’endpoint local same-origin `POST /api/v1/refresh` avec coalescing, réponse `202 Accepted` conforme §13.7.2 et garde-fous `403`, `405`, `400`, `503`.

**Independent Test**: Envoyer `POST /api/v1/refresh` (corps vide et `{}`) et des rafales concurrentes en vérifiant le réveil immédiat sans attendre `poll_interval`, le coalescing, puis les statuts `403`, `405`, `400` et `503`.

### Implementation for User Story 1

- [X] T004 [US1] Ajouter la validation explicite de corps (vide/espaces ou objet JSON vide `{}` borné à 1 024 octets), `refresh_method_not_allowed` (`405 Method Not Allowed`, `Allow: POST`, `Cache-Control: no-store`, enveloppe JSON `method_not_allowed`), le gestionnaire `refresh` (protection `verify_same_origin`, coalescing atomique, `202 Accepted` avec `queued`, `coalesced`, `requested_at`, `operations: ["poll", "reconcile"]`, `503` si canal absent/fermé) et la route statique `/api/v1/refresh` dans `src/dashboard.rs`
- [X] T005 [US1] Traiter `OperatorCommand::Refresh(guard)` dans `Orchestrator::run()` dans `src/orchestrator.rs` : journaliser `event = "operator_refresh_requested"`, exécuter `dispatch_allowed = self.reload_workflow()` puis `self.poll(dispatch_allowed)` (réconciliation + sondage/dispatch) annulable sur `shutdown`, réarmer `ticks` à `Instant::now() + period` et libérer `guard` en fin de cycle

### Tests for User Story 1

- [X] T006 [US1] Ajouter des tests unitaires complets pour `POST /api/v1/refresh` dans `src/dashboard.rs` couvrant : nominal corps vide et `{}`, coalescing de requêtes rapprochées puis réarmement après libération du garde, `403 Forbidden` (cross-origin `Origin`, `Origin: null`, port différent, `Sec-Fetch-Site: cross-site`, `Referer` externe, `Host` non local), `405 Method Not Allowed` sur `GET /api/v1/refresh` (ne tombe pas dans `404`), `400 Bad Request` (JSON invalide, champ inconnu, non-objet, corps > 1 024 octets) et `503 Service Unavailable` (canal absent ou fermé)
- [X] T007 [US1] Ajouter un test d’intégration dans `tests/orchestration.rs` vérifiant qu’avec un `poll_interval` long, `POST /api/v1/refresh` réveille immédiatement `reconcile` (arrêt d’un ticket devenu inéligible) et `poll` (détection et lancement d’un nouveau ticket éligible), et coalesce des requêtes concurrentes sans déclencher de sondages redondants

**Checkpoint**: User Story 1 est complète et vérifiable indépendamment.

---

## Phase 4: User Story 2 - Exposer `rate_limits` assaini dans `GET /api/v1/state` et `GET /api/v1/events` (Priority: P1)

**Goal**: Exposer le dernier instantané `rate_limits` de l’orchestrateur dans `GET /api/v1/state` et le flux SSE `GET /api/v1/events`, assaini conformément à `SPEC.md` §15.3.

**Independent Test**: Vérifier `rate_limits: null` initialement, puis la publication d’un instantané `rate_limits` sur `/api/v1/state` et `/api/v1/events`, sa persistance sur les métriques sans `rate_limits`, son remplacement par une mesure plus récente, la suppression de tout champ/en-tête sensible et la conservation des compteurs numériques.

### Implementation for User Story 2

- [X] T008 [US2] Implémenter `sanitize_rate_limits` dans `src/dashboard.rs` (filtrage récursif des clés sensibles/en-têtes/`raw`, suppression des clés `*token*` à valeur chaîne tout en conservant les compteurs numériques, caviardage des chaînes via `redact_secrets` et nettoyage d’URL, retour `None` si l’objet non vide est intégralement vidé) et exposer `"rate_limits"` dans `Projection::snapshot()`
- [X] T009 [US2] Transmettre `self.metrics.rate_limits.as_ref()` depuis `Orchestrator::publish_dashboard()` dans `src/orchestrator.rs` afin de maintenir `GET /api/v1/state` aligné sur `self.metrics.rate_limits`

### Tests for User Story 2

- [X] T010 [US2] Ajouter des tests unitaires dans `src/dashboard.rs` vérifiant `rate_limits: null` par défaut, l’exposition d’un snapshot non secret sur `/api/v1/state` et `/api/v1/events`, la suppression récursive des champs sensibles (`authorization`, `headers`, `api_key`, `access_token`, `cookie`, `secret`, `raw`), le caviardage des chaînes (`Bearer ...`, `ghp_...`, `sk-...`) et la conservation des compteurs numériques (`usedPercent`, `resetsAt`, `remaining_tokens`)
- [X] T011 [US2] Ajouter un test d’intégration dans `tests/orchestration.rs` vérifiant la propagation bout-en-bout de `SessionEvent::Metrics { rate_limits }` vers `GET /api/v1/state` (`null` → premier snapshot → conservé quand `rate_limits: None` → remplacé par snapshot plus récent, avec secrets/en-têtes filtrés)

**Checkpoint**: User Stories 1 et 2 fonctionnent et sont vérifiées indépendamment.

---

## Phase 5: User Story 3 - Exposer `session_id` et `state` sur les entrées `running` (Priority: P2)

**Goal**: Exposer `"session_id"` (`string | null`) et `"state"` (`string`) dans chaque entrée `running[]` de `GET /api/v1/state` (et SSE) ainsi que dans `running` de `GET /api/v1/{issue_identifier}`, sans casser le tableau de bord SolidJS.

**Independent Test**: Vérifier `running[0].session_id` (`null` avant démarrage de session puis identifiant actif) et `running[0].state` (état tracker courant, mis à jour après réconciliation) sur `GET /api/v1/state` et `GET /api/v1/{issue_identifier}`, ainsi que la réussite des tests SolidJS.

### Implementation for User Story 3

- [X] T012 [US3] Renseigner `state: run.ticket.state.trim().to_owned()` et `session_id: run.session.clone()` dans `Orchestrator::publish_dashboard()` dans `src/orchestrator.rs` et vérifier la sérialisation rétrocompatible via `ActiveRow` dans `src/dashboard.rs`

### Tests for User Story 3

- [X] T013 [US3] Ajouter des tests unitaires dans `src/dashboard.rs` vérifiant la présence et les valeurs de `session_id` (`null` puis chaîne) et `state` dans `running[]` de `GET /api/v1/state` et dans `running` de `GET /api/v1/{issue_identifier}` tout en préservant les champs existants
- [X] T014 [US3] Ajouter un test d’intégration dans `tests/orchestration.rs` couvrant l’évolution de `session_id` (`null` avant `SessionEvent::Started` puis valeur effective) et de `state` (état initial puis mis à jour lors d’une réconciliation) sur `GET /api/v1/state` et `GET /api/v1/{issue_identifier}`

**Checkpoint**: Toutes les user stories (US1, US2, US3) sont implémentées et testées.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Mettre à jour la documentation et les contrats, puis exécuter l’ensemble des vérifications locales.

- [X] T015 [P] Mettre à jour le contrat principal du tableau de bord `specs/018-dashboard-activity-git-detail/contracts/dashboard.md` pour référencer `POST /api/v1/refresh`, `rate_limits`, `session_id` et `state` (avec lien vers `specs/GH-81-http-api-refresh-rate-limits/contracts/http-api.md`)
- [X] T016 [P] Mettre à jour `README.md` dans la section « Consulter le tableau de bord local » pour documenter `POST /api/v1/refresh` (exemple `curl`, réponse `202`, coalescing, garde same-origin `403`, `405`), `rate_limits`, `session_id` et `state` avec le lien vers le contrat
- [X] T017 Exécuter la suite de tests Rust sans socket local (`cargo test --locked --lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace`) et les tests SolidJS (`npm --prefix dashboard test`), puis vérifier `git diff` par rapport aux critères d’acceptation

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Aucune dépendance — démarre immédiatement (`T001`).
- **Phase 2 (Foundational)**: Dépend de `T001` — bloque US1, US2 et US3 (`T002`, `T003`).
- **Phase 3 (US1)**, **Phase 4 (US2)**, **Phase 5 (US3)**: Dépendent de Phase 2. Les modifications portant sur `src/dashboard.rs` et `src/orchestrator.rs` s’exécutent séquentiellement par fichier, tandis que US1, US2 et US3 restent logiquement indépendantes.
- **Phase 6 (Polish)**: `T015` et `T016` sont parallélisables (`[P]`) ; `T017` s’exécute en dernier après toutes les modifications.

### Implementation Strategy

1. **MVP (US1)**: `T001` → `T002` → `T003` → `T004` → `T005` → `T006` → `T007`.
2. **Incrément US2 (`rate_limits`)**: `T008` → `T009` → `T010` → `T011`.
3. **Incrément US3 (`session_id` & `state`)**: `T012` → `T013` → `T014`.
4. **Documentation & Validation**: `T015` & `T016` → `T017`.
