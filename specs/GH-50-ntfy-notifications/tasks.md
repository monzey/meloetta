---

description: "Liste de tâches pour l’implémentation des notifications ntfy (GH-50)"
---

# Tasks: Notifications de publication et de revue de PR via ntfy (GH-50)

**Input**: Documents de conception depuis `/specs/GH-50-ntfy-notifications/`
**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/notifications.md](contracts/notifications.md), [quickstart.md](quickstart.md)

**Tests**: Inclus conformément à la constitution (Principe V) et aux critères d’acceptation du ticket GH-50.

## Format: `[ID] [P?] [Story] Description`

- **[P]** : Parallélisable (fichiers distincts, pas de dépendance incomplète)
- **[Story]** : User story couverte (`[US1]`, `[US2]`, `[US3]`, `[US4]`)

---

## Phase 1 : Setup (Structure partagée)

**Objectif** : Déclarer les nouveaux modules et exports sans casser les interfaces existantes.

- [X] T001 Déclarer `pub mod ntfy;` dans `src/adapters/mod.rs` et `mod notifications;` (avec réexport `pub use notifications::{DEFAULT_NOTIFICATION_CAPACITY, NotificationEvent, NotificationKind, Notifier};`) dans `src/orchestrator.rs`

---

## Phase 2 : Foundational (Prérequis bloquants)

**Objectif** : Mettre en place le modèle de configuration `notifications`, l’interface interne découplée `Notifier` + `NotificationEvent` et la file asynchrone bornée avec déduplication et expurgation.

- [X] T002 Implémenter `NotificationKind` (`pr_published`, `review_ready`, `ci_failed`, `attempt_failed`, `quota_wait`), `NotificationsSettings` (`deny_unknown_fields`), `NtfySettings` (`url` obligatoire non vide sans caractères de contrôle, `token` optionnel non vide sans caractères de contrôle, `events` défaut `[pr_published, review_ready]` dédupliqué, `timeout_ms` défaut `10000` strictement positif), `ResolvedNtfySettings`, validation stricte d’URL HTTP(S) avec hôte et chemin de topic non vide, résolution `$VAR_NAME` (`resolve` / `resolve_with`, variable absente/blanche traitée comme manquante) et `Settings::notification_secret_envs()` dans `src/workflow.rs`
- [X] T003 [P] Implémenter `NotificationEvent`, le trait objet-sûr `Notifier` (`subscribes`, `timeout`, `notify`), `NotificationQueue` (sémaphore borné `DEFAULT_NOTIFICATION_CAPACITY = 32`, abandon immédiat avec avertissement `event = "notification_dropped"` / `reason = "notification_queue_full"` en cas de saturation, worker FIFO asynchrone avec `tokio::time::timeout`, avertissement structuré `event = "notification_failed"` avec motif expurgé et `issue_id`/`issue_identifier` pour les événements de ticket) et la déduplication (`(kind, issue_id, commit)` pour `pr_published`/`review_ready`, `due_at` pour `quota_wait`) dans `src/orchestrator/notifications.rs`
- [X] T004 Intégrer `notifier: Option<Arc<dyn Notifier>>`, `notifications: NotificationQueue`, `with_notifier`, `with_notification_capacity`, `from_workflow_with_notifier` (en préservant `Orchestrator::new` et `Orchestrator::from_workflow`), le rechargement à chaud de `self.notifier` et la réinitialisation de la déduplication sur `scope_changed` dans `src/orchestrator.rs`

**Checkpoint** : La configuration typée, le trait `Notifier` et le répartiteur asynchrone borné sont prêts.

---

## Phase 3 : User Story 1 — Publication et mise en revue de PR via ntfy (Priorité : P1) 🎯 MVP

**Objectif** : Émettre `pr_published` et `review_ready` avec déduplication par `(kind, issue_id, commit)` et livrer les requêtes HTTP `ntfy` conformes.

**Test indépendant** : Un ticket publié puis passé en revue (en direct via `Outcome::ReviewReady` ou en arrière-plan via `follow_review` / `ReviewOutcome::Ready`) émet `pr_published` puis `review_ready`, sans doublon sur le même `(issue_id, commit)` et avec nouvelle notification sur un nouveau SHA ; l’adaptateur `ntfy` produit les en-têtes `Title`, `Click`, `Authorization: Bearer` (si configuré) et un corps texte court sûr.

- [X] T005 [US1] Mémoriser `(pull_url, commit)` sur `Running` lors de `ReviewObserved` / `TrackReview` et émettre `NotificationKind::PrPublished` (sur `TrackReview` et `Outcome::HandedOff`) ainsi que `NotificationKind::ReviewReady` (sur `Outcome::ReviewReady` et `follow_review` -> `ReviewOutcome::Ready`) dans `src/orchestrator.rs`
- [X] T006 [P] [US1] Implémenter `NtfyNotifier` (`reqwest::Client` sans redirections, `timeout`, `POST` vers l’URL du topic, en-têtes `Title` UTF-8, `Click` par type d’événement, `Authorization: Bearer <token>` optionnel, corps texte court sans secret ni sortie brute ni diff, gestion des statuts non-2xx et expurgation des erreurs réseau/timeout contenant l’URL complète ou le jeton) dans `src/adapters/ntfy.rs`
- [X] T007 [US1] Câbler la résolution de `notifications.ntfy`, la création de `NtfyNotifier` et l’injection de l’URL/jeton résolus dans `SecretRedactor` (et `Publisher::with_log_secrets`) dans `src/main.rs`
- [X] T008 [P] [US1] Ajouter les tests de contrat `ntfy` sans socket (en-têtes `Title`/`Click`/`Authorization`, corps pour les 5 événements, absence de fuite de secrets/URL/jeton dans les erreurs et statuts HTTP) dans `tests/ntfy_contract.rs`
- [X] T009 [P] [US1] Ajouter les tests HTTP réels sur socket local (`POST`, en-têtes, auth Bearer, sans auth, statut 500/401, timeout réel `reqwest`, erreur de connexion contenant l’URL expurgée) dans `tests/ntfy_http_contract.rs`
- [X] T010 [US1] Ajouter les tests d’orchestration pour `pr_published`, `review_ready` (en direct et via `follow_review`), déduplication par `(issue_id, commit)` et nouvelle révision sur nouveau SHA avec un double local de `Notifier` dans `tests/orchestration.rs`

**Checkpoint** : US1 fonctionne de bout en bout et passe les tests locaux sans socket (plus compilation vérifiée de `ntfy_http_contract`).

---

## Phase 4 : User Story 2 — Événements optionnels (`ci_failed`, `attempt_failed`, `quota_wait`) (Priorité : P2)

**Objectif** : Émettre les 3 alertes optionnelles lorsqu’elles sont explicitement activées dans `events`, tout en les gardant inactives par défaut.

**Test indépendant** : Sans surcharge `events`, aucune notification n’est envoyée pour `ci_failed`, `attempt_failed` et `quota_wait` ; lorsqu’ils sont ajoutés à `events`, chaque transition déclenche sa notification (incluant `review_pull_blocked` et `max_failures_reached` pour `attempt_failed`, et déduplication par `due_at` pour `quota_wait`).

- [X] T011 [US2] Émettre `NotificationKind::CiFailed` dans `follow_review` sur `ReviewOutcome::Failed` (avec `run_url`, `pull_url`, `commit`) et `NotificationKind::AttemptFailed` sur toutes les bascules en échec définitif (`Outcome::Permanent` hors arrêt gracieux, `review_pull_blocked`, `max_failures_reached` dans `follow_review` et `retry_due`, `prompt_render_failed`, `publication_agent_unavailable`, `workspace_handoff_failed`) dans `src/orchestrator.rs`
- [X] T012 [US2] Émettre `NotificationKind::QuotaWait` lorsque tous les agents configurés sont suspendus pour quota épuisé et qu’au moins un ticket attend dans `dispatch` (avec la prochaine échéance `due_at` minimale et déduplication par échéance) dans `src/orchestrator.rs`
- [X] T013 [US2] Ajouter les tests d’orchestration couvrant le filtrage par défaut et l’activation de `ci_failed`, `attempt_failed` (dont `Outcome::Permanent`, `review_pull_blocked` et `max_failures_reached`) et `quota_wait` (dédupliqué par échéance, réémis sur nouvelle échéance) dans `tests/orchestration.rs`

**Checkpoint** : US1 et US2 sont complètes et validées.

---

## Phase 5 : User Story 3 — Configuration, confidentialité des sous-processus et rechargement à chaud (Priorité : P1)

**Objectif** : Exclure les variables `$VAR_NAME` de notification de tous les sous-processus (hooks + 4 agents) et couvrir la validation et le rechargement dynamique.

**Test indépendant** : Les variables déclarées dans `notifications` sont absentes de l’environnement des hooks workspace et des quatre agents (`codex`, `antigravity`, `grok`, `claude`) ; un rechargement valide met à jour la configuration active à chaud et un rechargement invalide conserve la dernière configuration valide.

- [X] T014 [P] [US3] Ajouter `with_removed_envs` sur `Workspaces` dans `src/workspace.rs` et transmettre `self.workflow.settings.notification_secret_envs()` dans `Orchestrator::configured_workspaces` (`src/orchestrator.rs`)
- [X] T015 [P] [US3] Ajouter `with_removed_env` / `with_removed_envs` et filtrer les variables déclarées dans `src/adapters/codex.rs`, `src/adapters/antigravity.rs`, `src/adapters/grok.rs` et `src/adapters/claude.rs`
- [X] T016 [US3] Transmettre `config.notification_secret_envs()` aux `Workspaces` et aux quatre agents (`Codex`, `Antigravity`, `Grok`, `Claude`) dans `configure()` de `src/main.rs` et ajouter des tests unitaires de preflight `notifications` dans `src/main.rs`
- [X] T017 [P] [US3] Ajouter les tests de validation YAML (`notifications` absent/vide/nul, défauts, événements valides/inconnus, `timeout_ms`, résolution `$VAR_NAME` présent/absent/vide, URL HTTP(S) valide/invalide, clés inconnues, `hooks` inchangé) dans `tests/workflow.rs`
- [X] T018 [P] [US3] Ajouter les tests d’absence des variables d’environnement de notification dans les hooks (`tests/workspace.rs`) et chacun des quatre agents (`tests/codex_contract.rs`, `tests/antigravity_contract.rs`, `tests/grok_contract.rs`, `tests/claude_contract.rs`)
- [X] T019 [US3] Ajouter le test d’orchestration de rechargement à chaud de `notifications` (changement valide appliqué aux notifications suivantes ; modification invalide rejetée conservant la dernière configuration valide) dans `tests/orchestration.rs`

**Checkpoint** : Confidentialité des sous-processus, validation stricte et rechargement à chaud vérifiés.

---

## Phase 6 : User Story 4 — Saturation sans attente et résilience aux erreurs (Priorité : P1)

**Objectif** : Garantir et prouver que ni la saturation de la file bornée ni les erreurs/timeouts d’envoi ne bloquent ou n’interrompent l’orchestrateur, et que les journaux expurgent les secrets.

**Test indépendant** : Avec une capacité bornée saturée par un notificateur bloqué et avec des erreurs/timeouts simulés, l’orchestrateur continue à exécuter et remettre les tickets sans attendre, abandonne l’excédent avec avertissement et journalise `notification_failed` sans secret.

- [X] T020 [US4] Ajouter les tests d’orchestration vérifiant la saturation sans blocage (abandon immédiat au-delà de la capacité bornée, poursuite des cycles/remises), la tolérance aux erreurs et timeouts d’envoi, et la présence des champs structurés `event = "notification_failed"` / `event = "notification_dropped"` sans fuite de jeton ni d’URL dans `tests/orchestration.rs`

---

## Phase 7 : Polish & Documentation

**Objectif** : Documenter la fonctionnalité et exécuter toutes les vérifications locales.

- [X] T021 [P] Documenter la section `notifications`, le schéma YAML `ntfy`, les valeurs par défaut, la validation, le rechargement à chaud, la politique de saturation et la confidentialité des secrets (avec lien vers [contracts/notifications.md](contracts/notifications.md)) dans `README.md` (y compris la liste des sections connues et la section « Espaces de travail et secrets »)
- [X] T022 Exécuter la suite de tests locaux sans socket (`cargo test --locked --lib --bins --test antigravity_contract --test claude_contract --test codex_contract --test grok_contract --test ntfy_contract --test orchestration --test speckit --test workflow --test workspace`) et vérifier la compilation sans exécution de `ntfy_http_contract` (`cargo test --locked --no-run --test ntfy_http_contract`) ainsi que `cargo clippy` si disponible

---

## Dépendances et ordre d’exécution

- **Phase 1 (T001)** → **Phase 2 (T002–T004)** : prérequis bloquants.
- **Phase 3 (US1, T005–T010)** : MVP fonctionnel de bout en bout.
- **Phase 4 (US2, T011–T013)** : s’appuie sur `NotificationQueue` (Phase 2) et `src/orchestrator.rs` (T005).
- **Phase 5 (US3, T014–T019)** : T014, T015, T017, T018 parallélisables dès T002 terminé ; T016 dépend de T007, T014, T015.
- **Phase 6 (US4, T020)** : s’appuie sur T003–T005.
- **Phase 7 (T021–T022)** : documentation et vérification finale.

## Stratégie d’implémentation

1. Réaliser Phase 1 + Phase 2 (configuration, trait `Notifier`, file bornée).
2. Implémenter US1 + US2 dans l’orchestrateur et l’adaptateur `ntfy`, puis câbler `main.rs` et le filtrage d’environnement US3.
3. Écrire tous les tests ciblés (workflow, contrat ntfy sans socket + HTTP, orchestration, workspace et 4 agents).
4. Mettre à jour `README.md`, relire le diff complet contre les critères d’acceptation et exécuter toutes les vérifications locales.
