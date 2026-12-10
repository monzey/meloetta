---

description: "Liste des tâches pour l’intégration de l’adaptateur Grok CLI"
---

# Tâches — Adaptateur Grok CLI

**Entrée** : Documents de conception de `specs/017-grok-cli/` (`spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/grok-adapter.md`, `quickstart.md`)
**Prérequis** : `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/grok-adapter.md`
**Tests** : Inclus et requis par les critères d’acceptation du ticket et le principe V de la constitution.

## Format : `[ID] [P?] [Story] Description`

- **[P]** : exécutable en parallèle (fichiers distincts, sans dépendance sur une tâche incomplète)
- **[Story]** : scénario utilisateur associé (`US1`, `US2`, `US3`, `US4`)

---

## Phase 1 : Fondations partagées (prérequis bloquants)

**Objectif** : Mutualiser le canal Unix local de publication et la résolution d’exécutable avant d’ajouter Grok.

- [X] T001 Déplacer et mutualiser le canal Unix local de `src/adapters/antigravity/publication.rs` vers `src/adapters/publication.rs` (et supprimer `src/adapters/antigravity/publication.rs`) en paramétrant `Channel::open(agent_label: &str, review: bool)` et en exposant `request_publication` et `answer`
- [X] T002 Extraire la résolution et la vérification d’exécutabilité (`resolve_executable` / `is_executable` via `faccessat(..., X_OK)`) dans `src/adapters/mod.rs` et déclarer les modules `pub mod publication;` et `pub mod grok;`
- [X] T003 Mettre à jour `src/adapters/antigravity.rs`, `src/main.rs` et `src/adapters/github/publish/tests.rs` pour consommer `src/adapters/publication.rs` (avec `Channel::open("Antigravity", ...)`) et `resolve_executable` sans régression

**Point de contrôle** : Les tests existants d’Antigravity et de publication continuent de compiler et de passer sur le canal mutualisé.

---

## Phase 2 : User Story 1 — Sélectionner et exécuter Grok dans un workflow (Priorité : P1) 🎯 MVP

**Objectif** : Permettre la configuration de `grok` dans `agent.kind`, `agent.fallback` et `grok:`, valider l’exécutable au démarrage/rechargement, et lancer `grok` en mode headless isolé avec fichier de prompt `0600` hors de la copie.

**Test indépendant** : Valider le parsing YAML (`tests/workflow.rs`), le précontrôle de l’exécutable (`src/main.rs`) et l’exécution nominale sans fuite de jetons GitHub via `tests/grok_contract.rs`.

### Implémentation US1

- [X] T004 [US1] Ajouter `AgentKind::Grok` (`grok`, `as_str() -> "grok"`), la structure `GrokSettings` (`#[serde(default, deny_unknown_fields)]` avec `executable: "grok"`, `turn_timeout_ms: 3_600_000`, `stall_timeout_ms: 300_000`, `model: Option<String>`, `permission_mode: Option<String>`, `sandbox: Option<String>`), et les validations (`turn_timeout_ms > 0`, `model` non vide si renseigné, `permission_mode` dans `default|acceptEdits|auto|dontAsk|bypassPermissions|plan`, `sandbox` non vide si renseigné, message d’erreur mis à jour pour `AgentKind::Unknown`) dans `src/workflow.rs`
- [X] T005 [US1] Implémenter la structure `Grok`, son précontrôle (`Grok::new` avec diagnostic explicite `Grok executable is unavailable (grok.executable): ...`), la création/suppression du fichier de prompt temporaire `0600` hors de la copie (`--prompt-file`), et le lancement direct sans shell dans un groupe de processus dédié (`process_group(0)`, `--output-format stream-json`, `--cwd`, `--no-memory`, drapeaux optionnels `--model`/`--permission-mode`/`--sandbox`, `stdin = null`, environnement sur liste blanche excluant les jetons GitHub et `tracker_secret`) dans `src/adapters/grok.rs`
- [X] T006 [US1] Enregistrer `grok: Option<Grok>` dans `WorkflowAgents` (`supports_publication`, `run`) et dans `configure(workflow)` au démarrage et au rechargement à chaud dans `src/main.rs`

### Tests US1

- [X] T007 [P] [US1] Ajouter les tests de configuration `agent.kind: grok`, `agent.fallback: [antigravity, grok]`, valeurs par défaut `grok:` et rejet des configurations invalides (`turn_timeout_ms: 0`, `permission_mode` invalide, `model`/`sandbox` vides, doublons) dans `tests/workflow.rs`
- [X] T008 [P] [US1] Ajouter le test unitaire de précontrôle d’exécutable Grok absent ou non exécutable dans `src/main.rs`

**Point de contrôle** : Un workflow `grok` ou `fallback: [antigravity, grok]` se valide et lance l’exécutable Grok de façon isolée.

---

## Phase 3 : User Story 2 — Suivre l’exécution, les métriques et la bascule sur quota (Priorité : P1)

**Objectif** : Lire complètement le flux NDJSON `stream-json` et `stderr`, émettre `Started`, `Activity` et `Metrics`, classifier précisément toutes les erreurs/quotas (avec échéance relative ou RFC 3339), gérer annulation/timeout/inactivité et basculer sur un autre agent en cas de quota épuisé.

**Test indépendant** : Couvrir tous les scénarios de flux, d’erreurs, de métriques, d’annulation et de délai dans `tests/grok_contract.rs` et vérifier l’inactivité (`stall_timeout_ms`), les métriques et la bascule quota dans `tests/orchestration.rs`.

### Implémentation US2

- [X] T009 [US2] Implémenter la lecture complète de `stdout` (`stream-json` NDJSON, limite 10 MiB/ligne) et `stderr` dans `src/adapters/grok.rs` : émission de `SessionEvent::Started` dès réception de `session_id`, `SessionEvent::Activity` sur chaque événement de progression, `SessionEvent::Metrics` avec prise en charge camelCase (`inputTokens`/`cacheReadTokens`/`cacheWriteTokens`/`outputTokens`/`totalTokens`) et snake_case, détection prioritaire (`Authentication` > `Permission` > `Quota(reset)` > `Failure`) incluant `resets in ...` et `resets at <RFC3339>`, arrêt SIGTERM/SIGKILL sur annulation et `turn_timeout_ms`
- [X] T010 [US2] Raccorder `AgentKind::Grok` dans `src/orchestrator.rs` pour `stop_stalled` (`settings.grok.stall_timeout_ms`, désactivable si `<= 0`), l’enregistrement d’activité (`agent_activity`) et la normalisation de `Outcome::PublicationPending` (`grok_publication_pending`)

### Tests US2

- [X] T011 [P] [US2] Créer le faux exécutable `tests/fixtures/fake_grok.sh` (`#!/usr/bin/env bash`) couvrant les scénarios nominal, options (`--model`/`--permission-mode`/`--sandbox`), compteurs de tokens (camelCase complet et partiel), authentification manquante, refus de permission (stderr et `tool_call` `spawnError`), erreur diagnostique, résultat en erreur, flux tronqué, sortie non nulle, quota (sans échéance, `resets in ...`, `resets at ...`), conflit auth/quota, et attente pour annulation/timeout
- [X] T012 [US2] Créer la suite de tests de contrat `tests/grok_contract.rs` vérifiant la transmission du prompt via fichier temporaire `0600` hors copie (nettoyé après exécution), l’absence de jetons GitHub, la conservation de `XAI_API_KEY`/`GROK_HOME`, les événements `Started`/`Activity`/`Metrics`, la classification de tous les échecs/quotas, la remise locale après échec de lecture tracker et l’arrêt du groupe de processus sur annulation et timeout
- [X] T013 [P] [US2] Ajouter dans `tests/orchestration.rs` les tests d’orchestration pour Grok : `grok.stall_timeout_ms` (et désactivation si `<= 0`), collecte de métriques (tokens + durée dans les journaux `session_metrics` avec `agent_kind: "grok"` et snapshot dashboard), remise locale `.git/meloetta-local-handoff`, bascule sur quota (`[grok, codex]` / `[antigravity, grok]`), et rechargement à chaud de `WORKFLOW.md` avec Grok (valide et exécutable indisponible)

**Point de contrôle** : Toutes les issues, métriques, inactivités et bascules sur quota de Grok sont vérifiées automatiquement.

---

## Phase 4 : User Story 3 — Publier, suivre la revue GitHub ou remettre la copie localement (Priorité : P1)

**Objectif** : Permettre à Grok d’utiliser le canal Unix local `meloetta agent-tool` pour `github_publish`, `github_review_feedback` et `github_handoff` sans exposer les jetons GitHub, et appliquer la remise locale sans `github_publish`.

**Test indépendant** : Vérifier le parcours `agent-tool` bout en bout avec `fake_grok_publish.sh` dans `tests/github_contract.rs`, le rejeu/revue dans `src/adapters/github/publish/tests.rs` et la remise locale dans `tests/grok_contract.rs` / `tests/orchestration.rs`.

### Implémentation US3

- [X] T014 [US3] Connecter `Grok::with_publisher`, `Grok::supports_publication`, le canal mutualisé `publication::Channel::open("Grok", publisher.review_enabled())`, le suivi `PublicationSession` (`handed_off`, `review_retry`, `publication_requested`), les motifs `grok_publication_channel_unavailable` / `grok_publication_pending`, et la remise locale (`Outcome::LocalHandoff`) dans `src/adapters/grok.rs`

### Tests US3

- [X] T015 [P] [US3] Créer la fixture `tests/fixtures/fake_grok_publish.sh` (`#!/usr/bin/env bash`) et ajouter le test bout en bout du canal `meloetta agent-tool` pour Grok (avec isolation des jetons GitHub et suppression du socket après tentative) dans `tests/github_contract.rs`
- [X] T016 [P] [US3] Ajouter un test de publication et de remise en revue avec `AgentKind::Grok` (reprise après quota, `github_review_feedback`, `github_publish` brouillon, refus avant CI et `github_handoff` après CI) dans `src/adapters/github/publish/tests.rs`

**Point de contrôle** : La publication brouillon, les retours de revue, le handoff après CI et la remise locale fonctionnent avec Grok sans fuite de jetons.

---

## Phase 5 : User Story 4 — Tableau de bord et documentation (Priorité : P2)

**Objectif** : Afficher `Grok` et ses motifs dédiés dans toutes les vues du tableau de bord Solid et documenter l’utilisation de Grok dans `README.md`.

**Test indépendant** : Vérifier le rendu SSR des composants Solid (`dashboard/src/metrics.test.js`), compiler le bundle Vite et relire la documentation dans `README.md`.

### Implémentation US4

- [X] T017 [P] [US4] Ajouter `grok: 'Grok'`, le libellé neutre `agent_activity: 'Activité de l’agent'` et les libellés français des motifs dédiés Grok (`grok_executable_unavailable`, `grok_authentication_required`, `grok_permission_denied`, `grok_turn_timeout`, `grok_diagnostic_error`, `grok_missing_result`, `grok_result_failed`, `grok_exit_failed`, `grok_read_failed`, `grok_wait_failed`, `grok_invalid_json`, `grok_invalid_frame`, `grok_prompt_file_unavailable`, `grok_publication_channel_unavailable`, `grok_publication_pending`) dans `dashboard/src/App.jsx` et `grok: 'Grok'` dans `dashboard/src/Metrics.jsx`
- [X] T018 [P] [US4] Étendre `dashboard/src/metrics.test.js` pour tester le rendu de `Grok` dans les métriques par agent, les tentatives actives, les relances, les bascules sur quota et les motifs dédiés Grok
- [X] T019 [P] [US4] Documenter l’installation de Grok CLI, l’authentification (`grok login` / `XAI_API_KEY`), la configuration YAML (`agent.kind`, `agent.fallback`, `grok:`) et la politique de permissions headless (y compris l’autorisation de `meloetta agent-tool` pour la publication) dans `README.md`

**Point de contrôle** : Le tableau de bord affiche `Grok` partout et compile proprement ; `README.md` couvre tous les prérequis et réglages.

---

## Phase 6 : Finitions et vérifications finales

**Objectif** : Valider l’ensemble du dépôt dans les conditions de recette définies par le ticket et la constitution.

- [X] T020 Compiler le tableau de bord (`npm --prefix dashboard run build`) et exécuter ses tests (`npm --prefix dashboard test`)
- [X] T021 Exécuter la suite Cargo complète (`cargo test --locked`) et vérifier l’absence de régression
- [X] T022 Exécuter la construction du paquet Nix (`nix build`) et vérifier le binaire généré (`./result/bin/meloetta --help`)
- [X] T023 Relire le diff complet par rapport à `spec.md`, `plan.md`, `tasks.md` et aux critères d’acceptation du ticket GH-43

---

## Dépendances et ordre d’exécution

- **Phase 1 (Fondations)** : bloque toutes les phases suivantes (`T001` -> `T002` -> `T003`).
- **Phase 2 (US1)** : dépend de Phase 1 (`T004` -> `T005` -> `T006` ; tests `T007` et `T008` en parallèle après `T004`/`T006`).
- **Phase 3 (US2)** : dépend de Phase 2 (`T009` et `T010` puis `T011`/`T012`/`T013`).
- **Phase 4 (US3)** : dépend de Phase 1 et Phase 2 (`T014` puis `T015` et `T016` en parallèle).
- **Phase 5 (US4)** : `T017`, `T018`, `T019` exécutables en parallèle dès que les codes de motifs sont arrêtés.
- **Phase 6 (Vérifications)** : dépend de l’achèvement de toutes les phases précédentes (`T020` -> `T021` -> `T022` -> `T023`).
