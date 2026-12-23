# GH-111 — Filtre par login
## Summary
Valider le filtre commun puis calculer dispatchable à chaque normalisation.
## Technical Context
Rust, Cargo, devenv et serde_json existants. Aucun stockage ou accès supplémentaire.
## Constitution Check
Avant et après conception, conformité I–V. Les §§ cités dans spec.md sont couverts
par les adaptateurs, sans logique GitHub dans le cœur. Tests locaux par doubles.
## Project Structure
1. src/workflow.rs et src/main.rs pour la configuration.
2. src/adapters/github.rs et github/project.rs pour REST et GraphQL.
3. tests/orchestration.rs pour les transitions, README et profils pour les opérateurs.
4. Regrouper les tests HTTP Projects dans tests/github_contract/project.rs pour séparer les contrats avec sockets des tests de normalisation.
