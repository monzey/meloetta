---
description: "Tâches pour configurer codex.model dans WORKFLOW.md"
---

# Tâches — Configurer codex.model

**Entrées** [Spécification](spec.md), [plan](plan.md), [contrat](contracts/codex-model.md) et [guide de validation](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier les prérequis locaux décrits dans `specs/GH-80-configure-codex-model/quickstart.md` et les exclusions générées applicables dans `.gitignore`.

## Phase 2 — Fondations

- [X] T002 Confirmer le champ `thread/start.params.model` dans le schéma mentionné par `specs/GH-80-configure-codex-model/research.md` et vérifier la réutilisation du mode `record` de `tests/fixtures/fake_app_server.sh`.

## Phase 3 — US1 Choisir le modèle Codex (P1)

**But** — Valider l’option et transmettre le choix dès l’ouverture du fil.

**Test indépendant** — Comparer les requêtes des sessions avec un modèle renseigné et avec le défaut dans `tests/codex_contract.rs`. Vérifier les valeurs acceptées ou rejetées dans `tests/workflow.rs`.

- [X] T003 [P] [US1] Couvrir le champ absent, `null`, la chaîne valide conservée telle quelle et le rejet des valeurs invalides, y compris si Codex n’est pas sélectionné, dans `tests/workflow.rs` (FR-001, SC-001).
- [X] T004 [P] [US1] Vérifier la présence exacte ou l’absence de `model` dans les paramètres de `thread/start` et son absence pour le premier tour et le tour de continuation dans `tests/codex_contract.rs` (FR-002, SC-001).
- [X] T005 [US1] Ajouter `CodexSettings.model` dans `src/workflow.rs` avec la règle « Une chaîne doit contenir au moins un caractère autre qu’un blanc. Une valeur d’un autre type est rejetée, avec `null` traité comme une omission. » (FR-001).
- [X] T006 [US1] Ajouter `model` à `thread/start.params` lorsque renseigné dans `src/adapters/codex.rs` (FR-002).

## Phase 4 — US2 Changer le modèle à chaud (P1)

**But** — Observer la prise en compte du nouveau modèle, le rejet d’un changement invalide et le retour au défaut.

**Test indépendant** — Modifier le workflow d’un orchestrateur actif, observer les nouveaux fils et vérifier la reprise après correction.

- [X] T007 [US2] Étendre le test de rechargement dans `tests/codex_contract.rs` pour une modification valide du modèle seul, un modèle invalide puis le rétablissement du défaut et la reprise des départs (FR-003, FR-004, SC-002). Vérifier que `src/orchestrator.rs` conserve sa configuration tant que le nouveau workflow reste invalide.

## Phase 5 — Documentation et validation

- [X] T008 Documenter l’option, sa validation, le défaut local et le rechargement dans `README.md`, avec un exemple facultatif dans `WORKFLOW.md` (FR-005).
- [X] T009 Relire le diff selon `specs/GH-80-configure-codex-model/spec.md`, vérifier le formatage et exécuter la sélection Cargo de `specs/GH-80-configure-codex-model/quickstart.md` (SC-001, SC-002).

## Dépendances

T001 et T002 précèdent les tests de l’US1. T003 et T004 peuvent être écrites en parallèle dans deux fichiers. Elles précèdent T005 et T006. T007 s’appuie sur le choix du modèle de l’US1 et se valide avec un service en cours. T009 clôt les deux scénarios après la documentation. L’US1 fournit le choix initial du modèle. L’US2 vérifie sa mise à jour en service.
