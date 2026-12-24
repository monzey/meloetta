# Tasks: Activer la boucle de revue automatique

**Input**: Design documents from `/specs/GH-135-activer-revue-auto/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/workflow.md, quickstart.md

**Tests**: Demandés par la constitution et par SC-001 / SC-002. Un test de `tests/workflow.rs` caractérise le `WORKFLOW.md` du dépôt.

**Organization**: Une phase par user story. Les stories touchent le même `WORKFLOW.md` : les tests précèdent l’édition, puis les éditions se suivent.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Fichiers distincts, sans dépendance sur une tâche inachevée
- **[Story]**: US1, US2, US3

## Phase 1: Setup

**Purpose**: Confirmer l’absence de nouvelle dépendance et le contrat déjà documenté

- [x] T001 Vérifier que `Cargo.toml` ne gagne aucune crate et que `docs/github-publish.md` décrit déjà `github_publish.review.automatic` (`agent`, `max_rounds`, `instructions`, signal `automatic_review_pending`)

---

## Phase 2: Foundational

**Purpose**: Prérequis de validation déjà présents dans le workflow

**⚠️ CRITICAL**: La politique n’est valide que si l’agent est dans la préférence et si la revue projet reste hors des états actifs et terminaux

- [x] T002 Confirmer dans `WORKFLOW.md` que `agent.kind` vaut `codex`, que `review.status` vaut `In Review` et que `review.workflow` vaut `nix.yml`

**Checkpoint**: Le bloc peut être ajouté sans changer le moteur.

---

## Phase 3: User Story 1 — Revue automatique avant la colonne humaine (Priority: P1)

**Goal**: Le workflow du dépôt charge une politique `codex` / 3 tours / consignes Meloetta, en conservant `In Review` et `nix.yml`

**Independent Test**: Parser `WORKFLOW.md` et lire `github_publish.review.automatic`

### Tests for User Story 1

- [x] T003 [US1] Ajouter dans `tests/workflow.rs` un test du `WORKFLOW.md` réel qui exige `status` = `In Review`, `workflow` = `nix.yml`, `agent` = `codex`, `max_rounds` = 3, et des consignes citant `spec.md`, `plan.md`, `tasks.md`, `AGENTS.md`, `SPEC.md`, la constitution, les secrets, les tests, `docs/`, `README.md`, le fichier, le risque et un exemple

### Implementation for User Story 1

- [x] T004 [US1] Ajouter le bloc `automatic` sous `github_publish.review` dans `WORKFLOW.md`, conformément à `specs/GH-135-activer-revue-auto/contracts/workflow.md`

**Checkpoint**: Le parseur accepte le workflow du dépôt et la politique correspond au contrat.

---

## Phase 4: User Story 2 — Arrêt sur revue automatique en attente (Priority: P1)

**Goal**: Après publication, `automatic_review_pending` termine la tentative développeur

**Independent Test**: Le prompt rendu contient la consigne dans « Passage en revue »

### Tests for User Story 2

- [x] T005 [US2] Étendre le test de `tests/workflow.rs` pour exiger `automatic_review_pending` dans le prompt rendu d’un ticket décrit

### Implementation for User Story 2

- [x] T006 [US2] Mettre à jour la section `## Passage en revue` de `WORKFLOW.md` : après `github_publish`, si `github_handoff` renvoie `automatic_review_pending`, l’agent développeur termine sa tentative afin que Meloetta lance la revue automatique

**Checkpoint**: Le prompt rendu contient `automatic_review_pending` et reste dans le bloc conditionné par la revue.

---

## Phase 5: User Story 3 — Reprise après corrections (Priority: P1)

**Goal**: Les observations d’une revue automatique qui a demandé des corrections sont traitées à la reprise

**Independent Test**: Le prompt rendu le dit dans « Retours de revue »

### Tests for User Story 3

- [x] T007 [US3] Étendre le test de `tests/workflow.rs` pour exiger la prise en compte des corrections d’une revue automatique dans le prompt rendu

### Implementation for User Story 3

- [x] T008 [US3] Mettre à jour la section `## Retours de revue` de `WORKFLOW.md` pour traiter, à la reprise, les observations d’une revue automatique ayant demandé des corrections

**Checkpoint**: Les trois critères du prompt et du front matter sont verrouillés par le même test.

---

## Phase 6: Polish

**Purpose**: Vérification et périmètre documentaire

- [x] T009 Exécuter la commande de `specs/GH-135-activer-revue-auto/quickstart.md` et confirmer que `README.md` n’est pas modifié

---

## Dependencies & Execution Order

### Phase Dependencies

- Setup, puis fondation, puis US1, US2 et US3 dans cet ordre parce qu’elles éditent `WORKFLOW.md` et le même test.
- Polish après les trois stories.

### User Story Dependencies

- **US1**: après la fondation. Pas de dépendance sur US2 ou US3.
- **US2**: après US1 pour garder un seul passage d’édition du prompt, testable seule via la phrase `automatic_review_pending`.
- **US3**: après US2, testable seule via la phrase de reprise. Même fichier.

### Parallel Opportunities

- Aucune tâche `[P]`: `WORKFLOW.md` et `tests/workflow.rs` sont partagés.

---

## Parallel Example: User Story 1

```text
Pas de lancement parallèle : T003 puis T004 sur le même comportement.
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. T001 et T002.
2. T003 puis T004.
3. Le workflow charge la politique. US2 et US3 ajoutent le prompt développeur.

### Incremental Delivery

1. Politique YAML (US1).
2. Arrêt sur `automatic_review_pending` (US2).
3. Reprise après corrections (US3).
4. Commande Cargo du quickstart.

---

## Notes

- Ne pas ajouter de variable Liquid.
- Ne pas modifier `README.md` ni réécrire `docs/github-publish.md`.
- Les tests locaux excluent `github_contract` et `ntfy_http_contract`.
