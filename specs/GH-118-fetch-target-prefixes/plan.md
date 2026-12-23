# Plan GH-118
## Summary
Réutiliser github_publish avec target seul pour préparer la copie, puis rafraîchir avant écriture.
## Technical Context
Rust, Cargo, Git isolé, registre existant. Recherche puis contrat, règles, transfert et revue.
## Constitution Check
Avant et après conception, Symphony §§3.2, 9.3, 10.5, 15.5 respectés. Adaptateur GitHub seul, aucune dépendance ajoutée, tests locaux dans le profil devenv et doubles GitHub.
## Project Structure
src/adapters/github/publish.rs et ses modules binding, session, review et tests. README et profils dans docs.
