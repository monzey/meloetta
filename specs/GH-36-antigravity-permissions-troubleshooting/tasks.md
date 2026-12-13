# Tâches — Permissions headless Antigravity et dépannage du tableau de bord (GH-36)

**Entrées** : [plan.md](plan.md) · [spec.md](spec.md) · [research.md](research.md) · [data-model.md](data-model.md) · [contracts/documentation.md](contracts/documentation.md) · [quickstart.md](quickstart.md)

## Phase 1 — Préparation

- [X] T001 Vérifier l’état de la copie, les retours de revue (`github_review_feedback`) et la livraison de GH-67, GH-69, GH-70 et GH-71 dans `README.md` et `src/`.

## Phase 2 — Fondations

- [X] T002 Confirmer les formes exactes de commande, diagnostics et libellés dans `src/adapters/publication.rs`, `src/adapters/antigravity.rs`, `src/orchestrator.rs`, `src/dashboard.rs`, `dashboard/src/labels.js` et `package.nix`.

## Phase 3 — US1 · Permissions headless Antigravity (P1 — MVP)

**Objectif** : Fournir dans `README.md` un guide concret et sûr pour configurer `~/.gemini/antigravity-cli/settings.json` et `/permissions` en mode headless.

**Test indépendant** : Valider la syntaxe JSON de l’exemple `settings.json`, tester la règle `command(regex:...)` sur les commandes réellement générées par Meloetta et vérifier que les opérations hors périmètre restent non couvertes.

- [X] T003 [US1] Ajouter la sous-section `### Permissions headless Antigravity` dans `README.md` avec l’exemple JSON `~/.gemini/antigravity-cli/settings.json` (`permissions.allow`), la mention de `/permissions` dans `agy`, la règle `meloetta agent-tool` compatible avec le chemin absolu quoté (Nix `bin/.meloetta-wrapped` ou `bin/meloetta`, adaptation chemin fixe et `TMPDIR`) limitée à `(github_publish|github_review_feedback|github_handoff)`, et l’explication du périmètre accordé et hors périmètre (§10.5 et §15.5) (FR-001, FR-002, FR-003).
- [X] T004 [US1] Documenter dans la même sous-section de `README.md` le rôle et la priorité d’`antigravity.mode` (GH-67), `agentMode` et `toolPermission`, la sélection `auto` vs `default` depuis `agy` v1.5.7, le comportement d’`accept-edits`, l’effet de l’indisponibilité du sandbox Linux (user namespaces), l’ordre `deny > ask > allow`, le diagnostic d’un refus headless y compris avec code de sortie `0` (`stderr` -> `antigravity_permission_denied`), et les liens officiels Antigravity (FR-004).
- [X] T005 [US1] Ajouter dans la même sous-section de `README.md` la note et les exemples ciblés sur les sous-commandes requises par le projet (`git`, `cargo`, etc.), les wrappers ou hooks de réécriture (comme `rtk`) et les préfixes d’environnement, puis ajouter un lien vers `#permissions-headless-antigravity` dans `## Passer un ticket en revue` de `README.md` (FR-005).

## Phase 4 — US2 · Rappel dans la bascule sur quota (P2)

**Objectif** : Prévenir un blocage immédiat `antigravity_permission_denied` lors d’un basculement sur `fallback: [antigravity]`.

**Test indépendant** : Relire `## Reprendre un ticket après épuisement d’un quota` dans `README.md` et vérifier la présence du rappel explicite et du lien fonctionnel vers `#permissions-headless-antigravity`.

- [X] T006 [US2] Ajouter dans `## Reprendre un ticket après épuisement d’un quota` de `README.md` le rappel du prérequis de permissions headless pour `fallback: [antigravity]` avec renvoi vers `[permissions headless Antigravity](#permissions-headless-antigravity)` (FR-006).

## Phase 5 — US3 · Dépannage des statuts courants du tableau de bord (P2)

**Objectif** : Documenter les causes, journaux et actions de reprise pour les quatre statuts les plus fréquents du tableau de bord.

**Test indépendant** : Confronter chaque entrée de `### Dépannage des statuts courants` dans `README.md` aux libellés de `dashboard/src/labels.js`, aux journaux de `src/orchestrator.rs` et aux mécanismes GH-69 / GH-70 / GH-71.

- [X] T007 [US3] Ajouter la sous-section `### Dépannage des statuts courants` sous `## Consulter le tableau de bord local` dans `README.md` couvrant `antigravity_permission_denied`, `agent_quota_wait`, `issue_refresh_failed` (« Lecture du ticket impossible ») et `max_failures_reached` (FR-007).

## Phase finale — Validation et finition

- [X] T008 Vérifier automatiquement la validité JSON de l’exemple `settings.json`, les cas positifs et hors périmètre de la règle `command(regex:...)` et la validité des ancres internes dans `README.md` selon `specs/GH-36-antigravity-permissions-troubleshooting/quickstart.md` (SC-001, SC-002, SC-003).
- [X] T009 Exécuter la commande `cargo test` locale prescrite (sans `github_contract`) et vérifier `git diff --check` ainsi que la conformité finale du diff à `spec.md`, `plan.md` et `tasks.md` (SC-003).

## Dépendances et stratégie d’implémentation

- **Ordre** : Phase 1 (T001) et Phase 2 (T002) précèdent les modifications de `README.md`.
- **Édition séquentielle** : T003 à T007 portent toutes sur `README.md` et sont exécutées dans l’ordre pour éviter tout conflit d’édition ; US1 (T003–T005) constitue le premier incrément MVP, suivi de US2 (T006) puis US3 (T007).
- **Validation** : T008 et T009 valident l’ensemble de la livraison après complétion des trois user stories.
