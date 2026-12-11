# Tâches — Dépendances d’issues GitHub (GH-56)

## Phase 1 — Préparation

- [X] T001 Vérifier `FEATURE_DIR`, la checklist et les contrats de `specs/GH-56-github-issue-dependencies/`.

## Phase 2 — Socle

- [X] T002 Confirmer dans `src/workflow.rs` et `src/orchestrator.rs` le filtrage `dispatchable`, la réconciliation, le nettoyage terminal et la transmission du ticket complet à Liquid.

## Phase 3 — US1, attendre les prérequis

**Test indépendant** — Le contrat HTTP normalise les pages selon les labels et états en vigueur. L’orchestrateur attend, lance après fermeture et interrompt une tentative qui devient bloquée.

- [X] T003 [P] [US1] Étendre `tests/github_contract.rs` pour couvrir la sélection sans bloqueur, les labels, les pages, les identifiants inter-dépôts et l’actualisation avec bloqueurs mixtes et fermés.
- [X] T004 [P] [US1] Tester dans `tests/orchestration.rs` le passage de bloqué à éligible au poll suivant et le retrait avec conservation de la copie lors de l’apparition d’un bloqueur actif.
- [X] T005 [US1] Transmettre le contexte de routage effectif via `src/tracker.rs`, `src/workflow.rs` et `src/orchestrator.rs`, et adapter le double dans `src/adapters/github/publish/tests.rs`.
- [X] T006 [US1] Enrichir les lectures dans `src/adapters/github.rs`. Respecter les contraintes « ID GitHub positif converti en chaîne », « Numéro positif, présenté sous la forme `GH-N` dans le dépôt courant ou `owner/repo#N` dans un autre dépôt connu » et « État non vide, avec orthographe GitHub préservée ».

## Phase 4 — US2, gérer une lecture indisponible

**Test indépendant** — Le contrat distingue quota, erreur de page, `404` et `501` initial, avec reprise après un échec transitoire.

- [X] T007 [US2] Tester dans `tests/github_contract.rs` l’échec de tout le lot, le quota conservé après modification des labels, les réponses `404` et `501` et la reprise de sélection.
- [X] T008 [US2] Appliquer dans `src/adapters/github.rs` les règles de statut, d’échec atomique et de pagination, en réutilisant le mécanisme de débit.

## Phase 5 — US3, rendre les références dans Liquid

**Test indépendant** — Un prompt de lancement rend les trois champs d’un bloqueur fermé.

- [X] T009 [US3] Couvrir `issue.blocked_by` dans `tests/orchestration.rs` en utilisant la sérialisation actuelle de `src/workflow.rs`.

## Phase finale — Validation

- [X] T010 Documenter le périmètre, les erreurs et Liquid dans `README.md`.
- [X] T011 Relire les critères d’acceptation, vérifier le format Rust, compiler toutes les cibles et exécuter les tests Cargo décrits dans `specs/GH-56-github-issue-dependencies/quickstart.md` selon les accès disponibles.

## Dépendances et livraison

T001 et T002 précèdent les histoires. T003 et T004 peuvent être écrites en parallèle dans leurs fichiers respectifs. T005 précède T006. Les tests de chaque histoire précèdent son implémentation et US2 prolonge la lecture d’US1. US3 utilise le modèle de ticket existant. Le premier incrément couvre l’attente et la reprise automatique. La livraison couvre également les erreurs, le prompt et la documentation.
