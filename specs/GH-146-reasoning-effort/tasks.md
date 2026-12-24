# GH-146 — Tâches

## Préparation
- [X] T001 Vérifier les interfaces dans contracts/agents.md.

## Socle
- [X] T002 Tester dans tests/workflow.rs les types, blancs, retours ligne, omission et null.
- [X] T003 Ajouter dans src/workflow.rs une chaîne facultative, non vide après trim, sur une ligne.

## US1 — Transmission ou défaut
- [X] T004 [P] [US1] Tester les arguments dans tests/grok_contract.rs et tests/claude_contract.rs.
- [X] T005 [P] [US1] Vérifier chaque tour dans tests/codex_contract.rs.
- [X] T006 [US1] Transmettre les options dans src/adapters/{grok,claude,codex}.rs.

## US2 — Rechargement
- [X] T007 [US2] Tester changement, rejet puis remise à null dans tests/codex_contract.rs.

## Finalisation
- [X] T008 Documenter dans docs/cli-agents.md et docs/security.md puis valider selon quickstart.md.

## Ordre
Socle puis US1 (minimum utilisable, T004 et T005 indépendantes), puis US2 séquentielle et validation.
