# Tâches GH-73 — Claude Code CLI

## 1. Préparation

- [x] T001 Vérifier la copie, les conventions et la suite de référence décrite dans `specs/GH-73-claude-code-cli/quickstart.md`.

## 2. Socle

- [X] T002 Tester la sélection, les valeurs par défaut et la validation au démarrage et après rechargement dans `tests/workflow.rs`, `src/main.rs` et `tests/orchestration.rs`.
- [X] T003 Ajouter la configuration dans `src/workflow.rs` et sa résolution dans `src/main.rs`. Exécutable résolu depuis un chemin absolu ou le PATH. Délai absolu strictement positif, inactivité désactivée pour une valeur inférieure ou égale à zéro, modèle optionnel non vide, mode de permission optionnel parmi les valeurs documentées. (FR-001–002, SC-004)

## 3. US1 — Exécuter un ticket avec Claude

- [X] T004 [US1] Écrire le faux exécutable et les tests de lancement, d’environnement, de session, d’activité et de métriques dans `tests/fixtures/fake_claude.sh` et `tests/claude_contract.rs`.
- [X] T005 [US1] Implémenter le lancement, la sélection, l’activité expurgée et les métriques dans `src/adapters/claude.rs`, `src/adapters/mod.rs`, `src/main.rs`, `src/agent.rs` et `src/orchestrator.rs`. (FR-003–004, SC-002–003)
- [X] T006 [P] [US1] Couvrir les libellés de Claude côté Rust et web dans `src/dashboard.rs`, `dashboard/src/labels.js`, `dashboard/src/Metrics.jsx` et les tests du tableau de bord. (FR-004, SC-003)

## 4. US2 — Enchaîner les agents et diagnostiquer les échecs

- [X] T007 [US2] Tester les erreurs d’accès, le détail expurgé, le quota, les délais et l’annulation dans `tests/claude_contract.rs`. Vérifier l’inactivité et la bascule avec la fausse CLI, ainsi que la remise persistante après redémarrage, dans `tests/orchestration.rs`.
- [X] T008 [US2] Normaliser les échecs et raccorder l’inactivité et la bascule existantes dans `src/adapters/claude.rs` et `src/orchestrator.rs`. (FR-005, SC-004)

## 5. US3 — Publier sans transmettre les identifiants GitHub

- [X] T009 [US3] Couvrir les trois opérations, les conditions de remise et le transport dans `src/adapters/github/publish/tests.rs`, `tests/github_contract.rs` et `tests/fixtures/fake_claude.sh`.
- [X] T010 [US3] Raccorder le canal de publication et les issues de fin de tentative dans `src/adapters/claude.rs`, `src/main.rs` et `src/orchestrator.rs`. (FR-003, FR-006, SC-001–002)
- [X] T011 [P] [US3] Afficher les blocages Claude dans `src/adapters/github/publish/blocked.rs` et `dashboard/src/labels.js`, avec un test de commentaire GitHub. (FR-005–006)

## 6. Documentation et vérification

- [X] T012 [P] Documenter l’installation, l’authentification, les permissions et le YAML dans `README.md`. (FR-007)
- [X] T013 Relire le diff et exécuter les contrôles de `specs/GH-73-claude-code-cli/quickstart.md`.

## Dépendances

Le socle précède les scénarios. US1 établit la sélection et les événements. US2 et US3 réutilisent le lancement de US1. Les modifications communes à l’adaptateur et à l’orchestrateur sont séquentielles. Les libellés web peuvent être traités pendant le travail sur le flux, et la documentation pendant le travail sur le transport GitHub.

Valider d’abord un lancement nominal local, puis la bascule et la publication. Le parcours nominal s’exécute avec le faux binaire, la bascule avec deux moteurs et la publication avec un double du fournisseur et le canal local.
