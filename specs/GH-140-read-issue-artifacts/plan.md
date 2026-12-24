# Implementation Plan — GH-140
## Summary
Étendre le texte HTML puis ajouter la page REST après les sources prioritaires.
## Technical Context
Rust, reqwest sans redirection (10 s), serde_json, Cargo dans devenv. Aucun ajout de dépendance.
## Constitution Check
Avant et après conception, I–V respectés par la lecture seule (§§11 et 15),
le confinement dans l’adaptateur Rust, les tests unitaires et HTTP et les guides thématiques.
## Project Structure
Dans src/adapters/github/attachments.rs, partager Budget et écriture sécurisée.
Utiliser le client GitHub REST des deux parcours, y compris depuis project.rs.
Tester avec doubles locaux et tests/github_contract/project.rs en CI.
