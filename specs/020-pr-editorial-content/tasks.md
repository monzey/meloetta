# Tâches — Contenu éditorial des demandes de revue

## Phase 1 — Préparation

- [X] T001 Vérifier la copie GH-46, la sélection dans `.specify/feature.json` et les conventions de validation dans `WORKFLOW.md`.

## Phase 2 — Socle

- [X] T002 Relire les contrôles de périmètre et de SHA dans `src/adapters/github/publish.rs` et `src/adapters/github/publish/review.rs` avant d’y raccorder le contenu éditorial.

## Phase 3 — US1 · Publier selon le modèle du dépôt

**Test indépendant** — Publier et réviser la même PR avec le nouveau contenu puis vérifier le suivi CI et la remise.

- [X] T003 [US1] Couvrir création, mises à jour du corps et du titre dont le titre seul, relecture des notes, rejeu, neutralisation, suivi et remise dans `src/adapters/github/publish/tests.rs` (FR-001, FR-004, FR-005, SC-001, SC-003).
- [X] T004 [US1] Intégrer le titre, « chaîne non blanche sur une seule ligne, 200 caractères Unicode au maximum », et le corps, « chaîne Markdown non blanche de 8 000 caractères Unicode au maximum », au schéma partagé et au parcours POST/PATCH dans `src/adapters/github/publish.rs`. Conserver l’enveloppe et le contrôle de SHA (FR-001, FR-003, FR-004, FR-005).
- [X] T005 [P] [US1] Définir les sections dans `.github/PULL_REQUEST_TEMPLATE.md` et leurs consignes dans `WORKFLOW.md`. Vérifier le prompt rendu dans `tests/workflow.rs` (FR-006).

## Phase 4 — US2 · Conserver la compatibilité

**Test indépendant** — Publier avec les champs historiques, puis réviser avec le titre omis et soumettre des entrées invalides.

- [X] T006 [US2] Tester le défaut tiré du ticket, y compris un titre blanc ou multiligne et sa troncature Unicode, la conservation du titre existant, les sections historiques et les refus avant publication dans `src/adapters/github/publish/tests.rs` (FR-002, FR-003, FR-004, SC-002).
- [X] T007 [US2] Dériver le titre de création seulement si omis, conserver la paire historique « chacun une chaîne non blanche de 4 000 caractères Unicode au maximum » et appliquer « Fournir exactement `body` ou la paire `summary` et `checks`. Si un champ est fourni, sa valeur doit être du type déclaré. » dans `src/adapters/github/publish.rs`. Conserver `commit` requis, SHA complet de HEAD en 40 caractères hexadécimaux minuscules, et `draft` booléen facultatif (FR-002, FR-003, FR-004, FR-005).

## Phase 5 — Documentation et validation

- [X] T008 [P] Mettre à jour `README.md` et `specs/004-publish-pull-request/contracts/github-publish.md` (FR-006).
- [X] T009 Relire le diff et exécuter les contrôles de `specs/020-pr-editorial-content/quickstart.md` (SC-001 à SC-003).

## Dépendances

La préparation et le socle précèdent les histoires. Les deux histoires partagent le même module et les tests associés. T005 et T008 portent sur des fichiers distincts et peuvent avancer en parallèle des retouches Rust. T009 suit l’implémentation et la documentation.

US1 valide le parcours éditorial. US2 valide le maintien des anciens appels et les refus. Les deux doivent être terminées pour publier.
