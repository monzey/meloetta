# GH-119 — Publication depuis un fork
## Préparation
- [X] T001 Vérifier les frontières de SPEC.md et le profil devenv.nix.
## Fondations
- [X] T002 Tester dans tests/workflow.rs puis valider la tête facultative dans src/workflow.rs et isoler son accès dans src/main.rs et src/adapters/mod.rs.
## US1 — Publication unique (MVP)
- [X] T003 [US1] Simuler deux dépôts et un réseau étranger dans src/adapters/github/publish/tests.rs.
- [X] T004 [US1] Vérifier le réseau, séparer fetch et push et qualifier la PR dans src/adapters/github/publish.rs.
## US2 — Reprise fidèle
- [X] T005 [US2] Tester déclaration, refus et rejeu dans src/adapters/github/publish/tests.rs.
- [X] T006 [US2] Enregistrer et contrôler la tête dans src/adapters/github/publish/binding.rs et les identités REST dans src/adapters/github/publish.rs. Tête absente = cible.
## US3 — Révision du SHA courant
- [X] T007 [US3] Tester la revue du fork dans src/adapters/github/publish/tests.rs.
- [X] T008 [US3] Vérifier GraphQL et CI et diagnostiquer les restrictions dans src/adapters/github/publish/review.rs.
## Validation
- [X] T009 [P] Documenter les droits et limitations dans README.md.
- [X] T010 Vérifier le diff et les cibles Cargo.toml autorisées.
## Dépendances
Fondations puis US1 → US2 → US3, tests avant chaque incrément. T009 peut avancer en parallèle de chaque scénario.
