# Tâches : Signaler les blocages définitifs sur le ticket GitHub (GH-70)

**Entrée** : Documents de conception dans `specs/GH-70-blocked-issue-reporting/`
**Prérequis** : `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/blocked-reporting.md`, `quickstart.md`

## Format : `[ID] [P?] [Story?] Description avec chemin de fichier`

- **[P]** : Exécutable en parallèle (fichiers distincts, aucune dépendance sur une tâche incomplète)
- **[Story]** : User story correspondante (`US1`, `US2`, `US3`)

---

## Phase 1 : Prérequis fondateurs (interfaces internes et types partagés)

**Objectif** : Définir le contrat interne indépendant de GitHub et la sanitisation d’extrait requis par toutes les stories.

- [X] T001 [P] Ajouter `MAX_BLOCKED_EXCERPT_CHARS` (500), `BlockedReport` (`agent_kind: Option<AgentKind>`, `reason: String`, `excerpt: Option<String>`), `sanitize_blocked_excerpt` (réutilise `sanitize_turn_summary`, borne à 500 caractères et échappe `<!--` en `&lt;!--`) ainsi que la méthode `Agent::report_blocked` (défaut `Ok(())`) avec tests unitaires dans `src/agent.rs`
- [X] T002 [P] Ajouter `GitHubBlockedSettings` (`label: Option<String>`, `comment: bool` défaut `false`, `deny_unknown_fields`, `is_active()`), le champ optionnel `blocked` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) et `same_review_target` sur `GitHubPublishSettings`, la validation dans `Workflow::parse` (label non vide après `.trim()`, sans caractère de contrôle, distinct insensible à la casse de `tracker.required_labels`), ainsi que `Workflow::has_blocked_label` et l’exclusion dans `Workflow::eligible` dans `src/workflow.rs`

**Point de contrôle** : Les types de configuration et le contrat interne `Agent::report_blocked` compilent.

---

## Phase 2 : User Story 2 — Configuration optionnelle, validation et rechargement à chaud (P1)

**Objectif** : Garantir le caractère strictement optionnel de `github_publish.blocked`, la validation des champs et le rechargement à chaud sans perturber le suivi de revue existant.

**Test indépendant** : Valider le parsing, les erreurs de configuration, l’exclusion d’éligibilité et le rechargement à chaud sans effet de bord sur `ci_waiting`.

- [X] T003 [US2] Mettre à jour la comparaison de configuration de publication (`same_review_target`) lors du rechargement à chaud et de la reprise sur disque afin que la modification de `github_publish.blocked` seule n’invalide pas le suivi de revue/CI, et exclure les tickets portant `blocked.label` dans `reconcile_retry` et `scan_ready_reviews` dans `src/orchestrator.rs` et `src/orchestrator/recovery.rs`
- [X] T004 [P] [US2] Ajouter les tests de configuration, validation (label vide/blanc, caractère de contrôle, collision avec un label de routage, champ inconnu, `blocked: {}` inactif, valeurs par défaut) et d’exclusion d’éligibilité par `blocked.label` dans `tests/workflow.rs`

**Point de contrôle** : `tests/workflow.rs` couvre entièrement US2 (FR-001, FR-002, FR-003, FR-007).

---

## Phase 3 : User Story 1 — Signalement par label et/ou commentaire dédupliqué (P1) 🎯 MVP

**Objectif** : Poser le label configuré et/ou publier un commentaire français concis, sanitisé et dédupliqué sur l’issue GitHub lors de tout blocage définitif, sans aucune écriture supplémentaire si `blocked` n’est pas actif.

**Test indépendant** : Simuler un échec définitif côté orchestrateur (double `FakeAgent`) et côté adaptateur GitHub (`FakeGitHub` + contrat HTTP `github_contract`), vérifier label, commentaire, déduplication, sanitisation et no-op sans config.

- [X] T005 [US1] Ajouter `blocked: Option<GitHubBlockedSettings>`, `Publisher::with_api` et `Publisher::with_blocked` dans `src/adapters/github/publish.rs` et exposer `matching_label` en `pub(super)` dans `src/adapters/github/publish/review.rs`
- [X] T006 [US1] Implémenter `Publisher::report_blocked` dans `src/adapters/github/publish/blocked.rs` : no-op sans config active, vérification de l’issue (`GET /issues/{n}`, contrôle `id`/`number`/`pull_request` et `state == "open"`), pose idempotente du label (`POST /issues/{n}/labels` si absent, label de routage conservé), lecture paginée des commentaires (`GET /issues/{n}/comments?per_page=100&page=p`) pour déduplication sur le marqueur `<!-- meloetta:blocked reason=... -->`, et publication du commentaire français sanitisé (`POST /issues/{n}/comments`) avec libellés humains cohérents avec `dashboard/src/labels.js`
- [X] T007 [US1] Brancher `with_blocked` dans `configure` et déléguer `Agent::report_blocked` vers `Publisher::report_blocked` dans `WorkflowAgents` dans `src/main.rs`
- [X] T008 [US1] Capturer `last_excerpt` sur `Running<T>` depuis `SessionEvent::Activity` (`turn_summary` ou `ActivityStep` en échec), ajouter `Orchestrator::report_blocked` (court-circuité si `github_publish.blocked` est inactif, journalisation `event = "blocked_reported"` / `event = "blocked_report_failed"`), et l’appeler sur tous les blocages définitifs (`Outcome::Permanent` hors arrêt gracieux, `publication_agent_unavailable`, `prompt_render_failed`, `workspace_handoff_failed`, `ReviewOutcome::Blocked`) sans l’appeler sur `Outcome::HandedOff` ni sur les issues transitoires dans `src/orchestrator.rs`
- [X] T009 [P] [US1] Ajouter les tests unitaires sans socket de `Publisher::report_blocked` (label seul, commentaire seul, label + commentaire, label déjà présent, déduplication sur plusieurs pages, nouveau commentaire pour un autre motif, masquage des secrets et borne de taille, issue fermée ignorée, no-op sans config) dans `src/adapters/github/publish/tests.rs`
- [X] T010 [P] [US1] Ajouter les tests d’intégration d’orchestration sans socket (échec définitif avec extrait sanitisé, sans config `blocked` zéro appel, `Outcome::HandedOff` et `Outcome::Transient` sans signalement, `ReviewOutcome::Blocked`, rechargement à chaud activant/désactivant `blocked` sans casser `ci_waiting`, absence de boucle avec `blocked.label`) dans `tests/orchestration.rs`
- [X] T011 [P] [US1] Ajouter les tests de contrat HTTP GitHub (méthodes, chemins, en-têtes, payloads JSON de `POST /labels` et `POST /comments`, déduplication paginée, idempotence du label, no-op sans config) dans `tests/github_contract.rs`

**Point de contrôle** : US1 est complète et vérifiable indépendamment dans l’adaptateur, l’orchestrateur et le contrat HTTP.

---

## Phase 4 : User Story 3 — Tolérance aux erreurs API GitHub (P2)

**Objectif** : Vérifier qu’une erreur API, réseau ou limite de débit pendant le signalement journalise `event = "blocked_report_failed"`, laisse le ticket bloqué et n’interrompt jamais l’orchestrateur.

**Test indépendant** : Injecter une erreur lors de `report_blocked` côté adaptateur et orchestrateur et vérifier la poursuite du service sur d’autres tickets.

- [X] T012 [P] [US3] Ajouter les tests unitaires d’échec API (HTTP 403/500, réponse invalide) pour `Publisher::report_blocked` dans `src/adapters/github/publish/tests.rs`
- [X] T013 [P] [US3] Ajouter un test d’orchestration vérifiant qu’un `Err` de `report_blocked` conserve le ticket bloqué et laisse l’orchestrateur traiter un second ticket éligible sans interruption dans `tests/orchestration.rs`
- [X] T014 [P] [US3] Ajouter un test de contrat HTTP d’erreur API (500 et 429 `Retry-After`) pour `Publisher::report_blocked` dans `tests/github_contract.rs`

**Point de contrôle** : US3 est couverte et vérifiée à chaque couche (FR-009, SC-004).

---

## Phase 5 : Documentation et vérifications finales

**Objectif** : Documenter la fonctionnalité et valider l’ensemble des contrôles locaux autorisés.

- [X] T015 [P] Documenter `github_publish.blocked` (`label`, `comment`), la permission `Issues: Read and write` sur `MELOETTA_GITHUB_PUBLISH_TOKEN`, la conservation du label de routage avec exclusion d’éligibilité (prévention des boucles et procédure de déblocage), la déduplication des commentaires et la tolérance aux erreurs API dans `README.md`
- [X] T016 Exécuter la suite Cargo locale sans socket (`cargo test --locked --lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace`) et le contrôle de compilation de toutes les cibles de test (`cargo check --locked --tests`), puis relire le diff complet par rapport aux critères d’acceptation

---

## Dépendances et ordre d’exécution

- **Phase 1 (T001, T002)** : Peut démarrer immédiatement en parallèle ; bloque les phases suivantes.
- **Phase 2 (T003, T004)** : Dépend de T002.
- **Phase 3 (T005–T011)** : T005→T006→T007/T009/T011 ; T008 dépend de T001, T002, T003 ; T010 dépend de T008.
- **Phase 4 (T012–T014)** : Dépend de T006 et T008 ; les 3 tâches de test sont parallélisables entre fichiers.
- **Phase 5 (T015–T016)** : T015 peut être faite en parallèle dès la conception stabilisée ; T016 clôt l’implémentation.
