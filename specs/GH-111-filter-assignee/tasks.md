# GH-111
## Préparation
- [X] T001 Vérifier les lectures dans src/adapters/github.rs et src/adapters/github/project.rs.
## Fondation
- [X] T002 Tester dans tests/workflow.rs puis valider dans src/workflow.rs le login littéral facultatif composé de lettres et chiffres ASCII ou tirets, non vide après trim, en minuscules ASCII.
## US1 — Sélection (MVP)
- [X] T003 [P] [US1] Tester les cinq cas et appliquer le filtre REST dans src/adapters/github.rs et src/main.rs, puis vérifier les dépendances dans tests/github_contract.rs.
- [X] T004 [P] [US1] Tester les cinq cas et adapter les deux requêtes dans src/adapters/github/project.rs et couvrir la réaffectation HTTP dans tests/github_contract/project.rs.
## US2 — Après US1
- [X] T005 [US2] Tester retrait, arrêt, reprise et retour dans tests/orchestration.rs.
## Finalisation
- [X] T006 Documenter README.md, docs/github-adapter-profile.md et docs/github-project-adapter-profile.md puis exécuter quickstart.md et contrôler .github/workflows/nix.yml.
