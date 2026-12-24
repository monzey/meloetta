# Tasks: Repli du relecteur automatique

**Input**: Design documents from `/specs/GH-137-automatic-review-fallback/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/automatic-review-fallback.md, quickstart.md

**Tests**: Demandés par le ticket et par les scénarios de `spec.md`. Schéma dans `tests/workflow.rs`. Bascule et attente dans `tests/orchestration.rs`.

**Organization**: Le champ et `preference()` précèdent les stories. US1 valide la liste. US2 et US3 couvrent la sélection.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Fichiers distincts, sans dépendance sur une tâche inachevée
- **[Story]**: US1, US2, US3

## Phase 1: Setup

**Purpose**: Confirmer le périmètre, sans nouvelle dépendance

- [X] T001 Vérifier que `Cargo.toml` ne gagne aucune crate et que le périmètre reste `src/workflow.rs`, `src/orchestrator.rs`, `tests/workflow.rs`, `tests/orchestration.rs` et `docs/github-publish.md`

---

## Phase 2: Foundational

**Purpose**: Rendre le champ compilable et exposer l’ordre de préférence

**⚠️ CRITICAL**: Aucune story ne se termine avant cette phase

- [X] T002 Ajouter `fallback: Vec<AgentKind>` (défaut vide, absent toléré) et `AutomaticReviewSettings::preference()` dans `src/workflow.rs`, puis renseigner `fallback` sur les littéraux de `tests/orchestration.rs` et `src/adapters/github/publish/tests.rs`. Contrainte du data-model : liste vide si le champ est absent ; `preference()` renvoie `agent` puis `fallback` dans l’ordre déclaré

**Checkpoint**: Le crate compile. Une revue sans `fallback` reste un seul agent.

---

## Phase 3: User Story 1 — Déclarer un ordre de repli (Priority: P1)

**Goal**: Accepter une liste valide et rejeter inconnu, doublon et agent non configuré

**Independent Test**: Charger les documents du contrat `contracts/automatic-review-fallback.md`

- [X] T003 [P] [US1] Couvrir dans `tests/workflow.rs` l’absence et la liste vide, une liste valide, `preference()` dans l’ordre déclaré, puis le rejet d’un agent inconnu, d’un doublon avec `automatic.agent` ou dans `fallback`, et d’un agent absent de `agent.kind` et `agent.fallback`
- [X] T004 [US1] Valider ces règles dans `src/workflow.rs` au même endroit que le contrôle actuel de `review.automatic`. Contrainte : pas d’`Unknown` ; pas de doublon avec `agent` ni entre éléments ; chaque élément appartient à `agent.preference()`

**Checkpoint**: US1 démontrable sans changer `dispatch`

---

## Phase 4: User Story 2 — Relire avec le repli disponible (Priority: P1)

**Goal**: Lancer la revue sur le premier repli compatible sans attendre le principal ni consommer `max_rounds`

**Independent Test**: Principal suspendu, repli libre et capable de publier, accord avec `max_rounds: 1`

- [X] T005 [P] [US2] Ajouter dans `tests/orchestration.rs` la bascule : revue sur le repli qui peut publier avant le reset du principal, reprise `agent_quota_exhausted`, accord qui remet encore la pull request avec une borne d’un tour, et repli sans publication qui ne démarre pas
- [X] T006 [US2] Dans `dispatch` de `src/orchestrator.rs`, lorsque le cycle est en revue, parcourir `policy.preference()` en conservant `supports_publication` et le quota. Lancer le premier agent libre et renseigner `Resume` comme une bascule de quota. Ne pas modifier le traitement de `Outcome::QuotaExhausted` sur `ReviewCycle.rounds`

**Checkpoint**: US2 démontrable. L’attente de US3 utilise le même parcours.

---

## Phase 5: User Story 3 — Attendre l’échéance la plus proche (Priority: P1)

**Goal**: `agent_quota_wait` suit la préférence de revue, pas les agents extérieurs

**Independent Test**: Deux échéances différentes dans la préférence, reprise de la même revue à la plus proche

- [X] T007 [US3] Ajouter dans `tests/orchestration.rs` le cas où tous les agents de `policy.preference()` qui peuvent publier sont suspendus : `agent_quota_wait` jusqu’à l’échéance la plus proche parmi eux, puis reprise de la même revue. Un agent hors préférence ne fournit pas cette échéance

**Checkpoint**: US3 indépendant de la documentation

---

## Phase 6: Polish

**Purpose**: Guide opérateur et contrôle local

- [X] T008 Documenter `automatic.fallback` dans `docs/github-publish.md`, section « Ajouter une revue automatique avant la remise humaine » : champ facultatif, agents admissibles, bascule, échéance la plus proche, quota qui ne consomme pas `max_rounds`
- [X] T009 Exécuter la commande Cargo locale du ticket dans `quickstart.md`, sans `github_contract` ni `ntfy_http_contract`

---

## Dependencies

- T002 bloque T003, T004, T005 et T006
- T003 précède la clôture de T004
- T005 précède la clôture de T006
- T006 précède T007
- T008 et T009 suivent T004, T006 et T007

## Parallel example

Après T002 : T003 (`tests/workflow.rs`) et T005 (`tests/orchestration.rs`) portent sur des fichiers distincts.

## Implementation strategy

MVP : T002, T003, T004, T005 et T006. US3 ajoute l’échéance la plus proche sur le parcours déjà écrit. La documentation et la suite Cargo locale ferment le ticket.

## Format validation

Chaque tâche a une case, un identifiant, un fichier, et une story pour les phases US1 à US3.
