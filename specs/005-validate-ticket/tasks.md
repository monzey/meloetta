# Tâches GH-16 — Valider un ticket jusqu’à la PR

## Phase 1 — Préparation

- [X] T001 Vérifier les contrôles de départ dans devenv et les règles de copie dans `specs/001-orchestration-mvp/spec.md`.

## Phase 2 — Fondations

- [X] T002 Définir la configuration opt-in, `command` contient des arguments fixes et commence par un chemin d’exécutable absolu, `timeout_ms` est strictement positif, dans `src/workflow.rs`.

## Phase 3 — US1 Validation et PR

**Test indépendant** — Le faux app-server obtient la réussite pour HEAD et reçoit le lien de la PR pour ce SHA après appel explicite.

- [X] T003 [P] [US1] Tester l’activation facultative de la validation dans `tests/workflow.rs` (FR-001).
- [X] T004 [P] [US1] Étendre le faux app-server et le double GitHub pour vérifier le succès, les refus avant publication, le diagnostic d’empêchement et le délai dépassé du lanceur dans `tests/fixtures/fake_publish_app_server.sh` et `src/adapters/github/publish/tests.rs` (FR-001 à FR-004, SC-001, SC-002).
- [X] T005 [US1] Exécuter le lanceur configuré pour le SHA complet égal au HEAD courant et le chemin de la copie, borner sa durée et le diagnostic d’empêchement et terminer son groupe de processus dans `src/validation.rs` (FR-001, FR-002).
- [X] T006 [US1] Annoncer et relier l’outil au tour actif, enregistrer le succès pour le SHA et vérifier ce succès avant publication dans `src/adapters/codex.rs`, `src/main.rs` et `WORKFLOW.md` (FR-001 à FR-003).

## Phase 4 — US2 Suspension et reprise explicite

**Test indépendant** — Le lanceur signale un blocage de la boucle locale. Le ticket suivant démarre et le ticket bloqué reprend uniquement après l’action opérateur.

- [X] T007 [P] [US2] Tester le blocage de l’outil sans publication ni relance dans `src/adapters/github/publish/tests.rs` et le cycle de suspension, redémarrage, reprise et fermeture concurrente dans `tests/orchestration.rs` (FR-004, SC-002).
- [X] T008 [US2] Propager et journaliser le blocage avec la commande, la cause et le ticket, conserver le marqueur et préserver les règles de nettoyage de la copie dans `src/adapters/codex.rs`, `src/agent.rs`, `src/orchestrator.rs` et `src/workspace.rs` (FR-004).
- [X] T009 [US2] Ajouter la reprise ciblée opérateur dans `src/main.rs` et `src/workspace.rs` (FR-004).

## Phase finale — Recette

- [X] T010 Écrire le lanceur isolé et les procédures hôte, avec un essai du lanceur seul, dans `scripts/validate-meloetta.sh`, `README.md` et `specs/005-validate-ticket/quickstart.md` (FR-005, SC-003).
- [ ] T011 Vérifier le journal de suspension dans `tests/orchestration.rs` et relever le SHA avec le lien de la PR dans `src/adapters/github/publish.rs` et `src/adapters/github/publish/tests.rs`. Relire les changements et exécuter les contrôles de `specs/005-validate-ticket/quickstart.md` (FR-003, FR-004, SC-001 à SC-003).
- [ ] T012 Exécuter la recette sur un ticket réel si l’instance autorise la validation et consigner le résultat et le lien selon `specs/005-validate-ticket/quickstart.md` (FR-005, SC-003).

## Dépendances

La préparation précède la configuration. Les tests de chaque scénario précèdent son code. T003 et T004 peuvent être préparées simultanément. US2 réutilise le résultat du lanceur de US1. Valider les deux scénarios locaux avant la recette distante.

## Résultat dans la copie GH-16

- `cargo test --offline --locked --no-fail-fast`, exécuté avec la chaîne Rust locale, compte 41 succès et trois échecs dans `tests/github_contract.rs` à l’ouverture d’un socket TCP (`Operation not permitted`). `cargo test --offline --locked --test github_contract` reproduit les trois refus dans une extraction du commit de départ `a575ed1`.
- Parmi ces succès, les doubles vérifient le SHA et le lien de la PR dans le journal, ainsi que le ticket, la commande et la cause du blocage avant la reprise explicite.
- `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `bash -n scripts/validate-meloetta.sh` et `git diff --check` passent.
- `devenv shell -- cargo test --locked` échoue au téléchargement de l’entrée Nixpkgs car `github.com` ne se résout pas depuis cette instance.
- L’essai direct de `scripts/validate-meloetta.sh` retourne 124. Bubblewrap reçoit `Operation not permitted` à la création du socket `NETLINK_ROUTE`, avant l’extraction du commit. Le double du lanceur vérifie que le diagnostic d’empêchement est renvoyé au workflow.
- T011 reste ouverte jusqu’à la réussite de la suite requise. T012 reste ouverte jusqu’à la recette réelle et au relevé du lien de PR depuis l’hôte. Cette instance ne propose pas l’outil `validate_ticket`. La copie est conservée et l’issue GH-16 est ouverte.
