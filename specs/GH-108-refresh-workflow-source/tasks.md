# GH-108
## Préparation
- [X] T001 Vérifier SPEC.md §6.2 et les conventions de docs/operations.md
## Fondations
- [X] T002 Identifier les garanties de séparation dans src/workspace.rs
## US1 — Actualisation (MVP)
- [X] T003 [US1] Tester fusion distante et copie intacte dans tests/multi_workflow.rs
- [X] T004 [US1] Isoler et tester le transfert authentifié dans src/adapters/github/publish/source.rs
- [X] T005 [US1] Exposer la source de src/workspace.rs et synchroniser au poll dans src/orchestrator.rs
## US2 — Continuité
- [X] T006 [US2] Tester deux lancements après refus dans tests/multi_workflow.rs
- [X] T007 [US2] Journaliser et poursuivre après refus structurel dans src/orchestrator.rs
## Validation
- [X] T008 Documenter dans docs/operations.md et vérifier la sélection Cargo de quickstart.md

Procéder dans cet ordre pour les fichiers communs. La documentation peut avancer en parallèle de chaque scénario.
