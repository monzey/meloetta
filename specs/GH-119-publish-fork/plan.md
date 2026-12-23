# Implementation Plan — GH-119
## Summary
Sur main, étendre la publication de GH-113 et la revue de GH-114 au fork autorisé.
## Technical Context
Rust, Cargo, devenv, Git isolé, REST et GraphQL existants. Aucune dépendance nouvelle.
## Constitution Check
Avant et après conception, I–V respectés. Symphony §§10.5, 11.5 et 15.3–15.5, accès réservés à l’hôte, adaptateur seul responsable des protocoles, tests avec doubles et dépôts locaux.
## Project Structure
Phase 0 dans research.md. Phase 1 dans data-model.md, contracts/ et quickstart.md.
Phase 2 dans src/workflow.rs et src/main.rs pour la configuration puis src/adapters/github/publish pour le registre, le routage et les contrôles de revue.
