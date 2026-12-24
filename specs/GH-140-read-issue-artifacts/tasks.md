# GH-140 — Tâches
## Préparation
- [X] T001 Vérifier les limites dans src/adapters/github/attachments.rs.
## Socle
- [X] T002 Repérer le client REST commun dans src/adapters/github/project.rs.
## US1 — MVP HTML
- [X] T003 [US1] Tester les extensions et rejets dans src/adapters/github/attachments.rs.
- [X] T004 [US1] Accepter html et htm en issue et revue dans src/adapters/github/attachments.rs.
## US2 — Documents
- [X] T005 [P] [US2] Tester les deux adaptateurs et les pannes HTTP dans tests/github_contract/project.rs.
- [X] T006 [P] [US2] Tester noms, types, liens et budgets dans src/adapters/github/attachments.rs.
- [X] T007 [US2] Lire une page bornée, journaliser les erreurs et partager le stockage dans src/adapters/github/attachments.rs et project.rs. Corps UTF-8 sans nul, hors binaires, au plus 5 Mio.
## Finition
- [X] T008 Documenter dans docs/security.md, docs/github-adapter-profile.md et docs/github-project-adapter-profile.md.
- [X] T009 Contrôler le diff et exécuter la sélection de quickstart.md.

Ordre T001 → T002 → US1 (texte valide seulement) → US2 (trois types et conservation sur erreur) → finition.
Les tests HTTP T005 peuvent aussi avancer en parallèle des tests HTML T003.
