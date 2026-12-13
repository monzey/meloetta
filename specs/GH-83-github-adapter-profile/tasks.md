# Tâches — Profil GitHub et posture de sécurité (GH-83)

[Plan](plan.md) · [Spécification](spec.md)

## Phase 1 — Préparation

- [X] T001 Vérifier la copie, les retours de revue et le profil Symphony dans `SPEC.md`.

## Phase 2 — Inventaire

- [X] T002 Relever les règles, diagnostics et schémas dans `src/workflow.rs`, `src/adapters/github.rs`, `src/adapters/github/publish/` et les quatre adaptateurs d’agents.

## Phase 3 — US1 · Contrat GitHub

Contrôle indépendant. Ouvrir le profil depuis le README et confronter chaque
famille de diagnostic et les trois outils à leurs sources.

- [X] T003 [US1] Rédiger la configuration, les lectures et la normalisation dans `docs/github-adapter-profile.md` (FR-001).
- [X] T004 [US1] Cartographier les formes publiques et décrire les trois outils dans `docs/github-adapter-profile.md` (FR-002, FR-003).
- [X] T005 [US1] Lier le profil depuis `README.md` (FR-001, SC-001).

## Phase 4 — US2 · Posture des agents

Contrôle indépendant. Comparer les quatre politiques du README aux adaptateurs
et aux réglages de GH-82.

- [X] T006 [US2] Consolider isolation, secrets, approbation, sandbox, demandes interactives et durcissement dans `README.md` (FR-004, SC-002).

## Phase 5 — US3 · Concurrence et extensions

Contrôle indépendant. Comparer l’introduction, la valeur du dépôt et l’inventaire
aux fonctionnalités livrées.

- [X] T007 [US3] Corriger l’introduction et préciser la valeur du dépôt dans `README.md` (FR-005).
- [X] T008 [P] [US3] Recenser les extensions et restrictions du profil dans `SPEC.md` §18.2 (FR-005).

## Phase finale — Validation

- [X] T009 Vérifier les liens et relire le diff de `README.md`, `SPEC.md` et `docs/github-adapter-profile.md` (SC-001 à SC-003).
- [X] T010 Exécuter les tests locaux décrits dans `specs/GH-83-github-adapter-profile/quickstart.md` (SC-003).

## Dépendances

T001 et T002 précèdent les trois parcours. US1 constitue le premier incrément
livrable. Les tâches du README se suivent et T008 peut avancer en parallèle
de ces retouches. La validation finale porte sur l’ensemble de la livraison.
