# GH-114 — Tâches
## Préparation
- [X] T001 Vérifier les frontières Symphony et le suivi dans src/orchestrator.rs
## Fondations
- [X] T002 Définir configuration, limite positive et verdict dans src/workflow.rs et src/agent.rs
## US1 — remise après accord (MVP)
- [X] T003 [P] [US1] Tester le contrôle préalable dans tests/orchestration.rs
- [X] T004 [US1] Séparer contrôle et remise dans src/adapters/github/publish/review.rs et protéger les outils dans session.rs
## US2 — correction sur la même PR
- [X] T005 [US2] Tester deux SHA dans tests/orchestration.rs
- [X] T006 [US2] Router les rôles et transmettre les observations dans src/orchestrator.rs
## US3 — reprise et borne
- [X] T007 [US3] Tester interruption et limite dans tests/orchestration.rs
- [X] T008 [US3] Enregistrer cible, compteur et verdict dans src/orchestrator/recovery.rs
## Validation
- [X] T009 [P] Documenter dans README.md et vérifier les cibles locales de Cargo.toml

Progression T001 → T002 → US1 → US2 → US3 → validation. Les scénarios de test et la documentation peuvent être préparés en parallèle des adaptateurs.
