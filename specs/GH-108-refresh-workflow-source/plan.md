# GH-108 — Actualisation du clone
## Summary
Actualiser en arrière-plan au poll puis rappeler la relecture Symphony §6.2. Distinguer refus structurel et erreur de validation.
## Technical Context
Rust, Tokio et Git existants. Un seul transfert borné par workflow. Aucune migration.
## Constitution Check
Avant et après conception, conformité I–V par maintien du dernier workflow, adaptateur Git séparé, Cargo avec profil devenv, tests locaux et guide opérations. Aucune dépendance ajoutée.
## Project Structure
Phase 0 dans research.md. Phase 1 dans data-model.md et quickstart.md, sans nouvelle interface publique.
Phase 2 dans src/adapters/github/publish/source.rs, src/workspace.rs et src/orchestrator.rs avec tests/multi_workflow.rs.
