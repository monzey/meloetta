# Tâches — Dossiers Spec Kit par ticket (GH-55)

## Phase 1 — Préparation

- [X] T001 Vérifier la cible du ticket, la composition des templates et l’état local avec `.specify/scripts/bash/check-prerequisites.sh` et `.specify/scripts/bash/resolve-template.sh`.

## Phase 2 — Socle

- [X] T002 Préparer dans `tests/speckit.rs` les fixtures Git locales et les assertions JSON utilisées pour les trois scénarios.

## Phase 3 — US1, démarrage parallèle

**Test indépendant** Deux clones d’un seul commit créent GH-49 et GH-50 en parallèle.

- [X] T003 [US1] Ajouter le test des deux créations de même titre et la vérification du template dans `tests/speckit.rs`.
- [X] T004 [US1] Accepter le numéro GitHub positif en décimal sous la forme `--issue GH-N` et réserver le préfixe correspondant dans `.specify/scripts/bash/create-new-feature.sh`.

## Phase 4 — US2, reprise d’un ticket

**Test indépendant** Relancer la préparation avec un titre différent, puis vérifier les points d’entrée de planification et de validation sur branche et en HEAD détaché.

- [X] T005 [US2] Tester dans `tests/speckit.rs` la reprise, y compris d’un dossier sans `spec.md`, la restauration de la sélection, la branche et le HEAD détaché. Couvrir les paramètres incompatibles, l’absence du template et le refus d’une ambiguïté.
- [X] T006 [US2] Résoudre l’unique dossier du ticket sur la branche et partager cette recherche avec la création dans `.specify/scripts/bash/common.sh` et `.specify/scripts/bash/create-new-feature.sh`.
- [X] T007 [US2] Prescrire le passage de l’identifiant du ticket, l’identification du dossier existant et la vérification des prérequis dans `WORKFLOW.md`. Tester le rendu du prompt dans `tests/speckit.rs`.

## Phase 5 — US3, reprise d’un dossier historique

**Test indépendant** Sélectionner un dossier parmi deux dossiers partageant un préfixe historique.

- [X] T008 [US3] Couvrir dans `tests/speckit.rs` la sélection par chemin complet et le fonctionnement historique de la création séquentielle hors tickets.
- [X] T009 [US3] Documenter la sélection explicite d’un dossier historique dans `WORKFLOW.md`.

## Phase 6 — Vérification

- [X] T010 Vérifier les scénarios de `specs/GH-55-speckit-issue-directories/quickstart.md` et la suite Cargo, puis contrôler le diff et l’absence de modifications des anciens dossiers.

## Dépendances et livraison

T001 et T002 précèdent les tests. Les tests de chaque scénario précèdent sa
validation. Les changements de création et de résolution sont partagés entre US1
et US2. Une fois les fixtures prêtes, les assertions historiques peuvent être
préparées indépendamment de la rédaction du workflow. Le minimum livrable couvre
les dossiers distincts de l’US1, puis la reprise et la compatibilité des US2 et US3.
