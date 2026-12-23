# GH-118
## Préparation
- [X] T001 Vérifier les contrats et fixtures dans src/adapters/github/publish/tests.rs
## Fondations
- [X] T002 Tester puis valider noms, préfixes à étoile finale unique et suffixe non vide, protection des sources dans src/adapters/github/publish/binding.rs
## US1 — Cible tardive
- [X] T003 [US1] Tester import sélectif et absence dans src/adapters/github/publish/tests.rs
- [X] T004 [US1] Préparer sans réservation et rafraîchir avant publication dans src/adapters/github/publish.rs et publish/session.rs
## US2 — Reprise
- [X] T005 [US2] Tester registre et conflits sans perte dans src/adapters/github/publish/tests.rs
- [X] T006 [US2] Filtrer les PR par association dans src/adapters/github/publish/review.rs et synchroniser les conflits dans src/adapters/github/publish.rs
## Validation
- [X] T007 Documenter les règles, le contrat et les erreurs dans README.md, docs/github-adapter-profile.md et docs/github-project-adapter-profile.md, puis exécuter la sélection Cargo du quickstart
## Ordre
T001 puis T002 puis US1 (MVP), US2 et validation. Les contrôles de schéma US1 et du registre US2 peuvent être relus en parallèle.
