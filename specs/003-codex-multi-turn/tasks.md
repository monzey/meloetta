# Tâches GH-4 — Plusieurs tours Codex dans la même session

## Préparation et fondations

- [X] T001 Vérifier la cible Spec Kit, la checklist et les exclusions Cargo dans `.gitignore`.

## US1 — Poursuivre un ticket encore éligible

Test indépendant — Configurer deux tours, observer un thread, deux tours distincts, deux relectures et la fin normale.

- [X] T002 [P] [US1] Tester le défaut, les entiers positifs et les valeurs invalides dans `tests/workflow.rs` (FR-001).
- [X] T003 [P] [US1] Tester les plafonds de un, deux et trois tours, les prompts et la réutilisation via `tests/orchestration.rs` et `tests/fixtures/fake_app_server.sh` (FR-001–FR-003, SC-001).
- [X] T004 [US1] Capturer au lancement le plafond strictement positif dans la plage d’un entier non signé de 64 bits, avec un défaut de 20, dans `src/workflow.rs`, `src/agent.rs` et `src/orchestrator.rs` (FR-001).
- [X] T005 [US1] Démarrer les tours séquentiels dans le même processus et thread, puis relire le ticket après chaque succès dans `src/adapters/codex.rs`, `src/orchestrator.rs` et `src/agent.rs`. Adapter `tests/codex_contract.rs` (FR-002–FR-003).

## US2 — Arrêter une tentative avant le plafond

Test indépendant — Simuler un retrait ou un incident avant le plafond, puis compter les tours et contrôler le résultat.

- [X] T006 [US2] Tester le retrait, l’échec du deuxième tour et l’échec de relecture dans `tests/orchestration.rs` avec `tests/fixtures/fake_app_server.sh`. Vérifier le nombre de tours même après le nettoyage terminal (FR-003–FR-004, SC-002).
- [X] T007 [US2] Réutiliser le traitement existant du retrait et arrêter la tentative en cas d’erreur dans `src/orchestrator.rs` et `src/adapters/codex.rs` (FR-003–FR-004).

## Validation

- [X] T008 Documenter la valeur configurée dans `README.md`, relire le diff selon FR-001–FR-004 et rendre compte des vérifications de `specs/003-codex-multi-turn/quickstart.md`.
- [X] T009 Vérifier chaque requête dans `tests/fixtures/fake_app_server.sh` et `tests/orchestration.rs`, y compris l’absence de tour supplémentaire après un retrait au plafond. Employer des identifiants de requête valides sur toute la plage du plafond dans `src/adapters/codex.rs` (FR-001–FR-003, SC-001–SC-002).

## Dépendances et stratégie

T001 précède les tests. T002 et T003 portent sur des fichiers indépendants. T004 précède T005. T006 réutilise le banc de T003 et précède T007. US1 fournit le premier incrément, US2 complète les conditions d’arrêt. T008 valide les deux scénarios et T009 renforce leur couverture.
