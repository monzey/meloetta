# GH-143 — File opérationnelle

## Phase 1 — Préparation
- [X] T001 Vérifier les projections de src/dashboard.rs et la sélection Cargo de quickstart.md.
## Phase 2 — Fondations
- [X] T002 Tester la lecture de clôture dans src/adapters/github/publish/tests.rs puis ajouter le contrat dans src/agent.rs, src/main.rs et src/adapters/github/publish.rs.
## Phase 3 — US1 (P1, MVP)
- [X] T003 [P] [US1] Tester erreur, ouverture et clôture au poll dans tests/orchestration.rs.
- [X] T004 [P] [US1] Tester puis filtrer la file dans dashboard/src/filters.test.js et dashboard/src/filters.js.
- [X] T005 [US1] Réconcilier les résultats récents (50 maximum, URL de PR facultative) dans src/orchestrator.rs et aligner le hub dans src/dashboard.rs.
## Phase 4 — US2 (P1)
- [X] T006 [US2] Tester la reprise terminale et les cumuls dans tests/orchestration.rs puis appliquer le contrôle à la restauration dans src/orchestrator.rs.
## Phase 5 — Validation
- [X] T007 Documenter dans docs/dashboard.md et exécuter quickstart.md.

## Dépendances et stratégie
Suivre les phases dans l’ordre. T003 et T004 sont indépendantes. Pour US2,
la lecture du fichier de sauvegarde peut se vérifier en parallèle du guide.
Valider US1 par la disparition au poll et US2 par la première projection restaurée.
