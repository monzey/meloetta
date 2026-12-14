# Tâches — Publier dans un dépôt distinct du tracker

**Entrées** [Spécification](spec.md), [plan](plan.md), [contrat](contracts/publication.md)

## Préparation

- [X] T001 Vérifier les conventions, les artefacts et la sélection du dossier via `.specify/scripts/bash/check-prerequisites.sh`.

## Fondations

- [X] T002 Couvrir le dépôt « facultatif au format `owner/repo` », son repli sur le tracker, les valeurs invalides et le rendu de la référence de fermeture dans `tests/workflow.rs` (FR-001, FR-002).
- [X] T003 Valider le dépôt, résoudre sa valeur effective et qualifier la référence de fermeture dans `src/workflow.rs` et `WORKFLOW.md` (FR-001, FR-002).

## US1 — Publier dans le dépôt du projet

Test indépendant — Synchroniser une base distante, créer et mettre à jour une PR, puis signaler un blocage avec un tracker séparé. Rejouer le parcours historique en omettant la destination.

- [X] T004 Tester les destinations Git et API, le lien complet, la réutilisation et les écritures de blocage dans `src/adapters/github/publish/tests.rs` (FR-002, FR-003, SC-001, SC-004).
- [X] T005 Relier la publication et la synchronisation à la destination effective dans `src/main.rs` et diriger les écritures d’issue vers le tracker dans `src/adapters/github/publish.rs` et `src/adapters/github/publish/blocked.rs` (FR-001 à FR-003).

## US2 — Suivre et reprendre une revue

Test indépendant — Rejouer l’attente CI et la reprise de conflit après redémarrage, puis vérifier le comportement si la destination change.

- [X] T006 Tester les appels de revue et CI dans `src/adapters/github/publish/tests.rs` et la reprise dans `tests/orchestration.rs` (FR-003, FR-004, SC-002).
- [X] T007 Cibler la revue sur la destination effective et revalider la configuration de la reprise dans `src/adapters/github/publish/review.rs`, `src/orchestrator.rs` et `src/orchestrator/recovery.rs` (FR-003, FR-004).

## US3 — Distinguer les tickets homonymes

Test indépendant — Publier deux tickets de trackers différents portant le même numéro et vérifier le refus d’une PR associée à un tracker étranger avant écriture.

- [X] T008 Couvrir les collisions et la compatibilité des branches dans `src/adapters/github/publish/tests.rs` (FR-005, SC-003, SC-004).
- [X] T009 Appliquer « dépôt du tracker et numéro GitHub positif » à l’identité de branche et vérifier le lien de la PR dans `src/adapters/github/publish.rs` et `src/adapters/github/publish/review.rs` (FR-005).

## Documentation et validation

- [X] T010 Documenter la configuration et les droits des deux dépôts dans `README.md` (FR-006).
- [X] T011 Relire les critères d’acceptation, contrôler le format et exécuter la suite locale indiquée dans `quickstart.md` (SC-001 à SC-004).

## Dépendances

La configuration précède l’adaptateur. Publier vers la bonne destination fournit le premier incrément et permet ensuite de vérifier la revue. Les tests de configuration et la documentation peuvent être préparés indépendamment. Les tests de revue et d’identité partagent le même double GitHub et s’exécutent après la préparation de ce double.
