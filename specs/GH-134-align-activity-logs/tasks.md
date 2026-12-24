# Tasks: Journaux d’activité alignés

**Input**: Design documents from `/specs/GH-134-align-activity-logs/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/activity.md, quickstart.md

**Tests**: Demandés par la spec (SC-001 à SC-004) et le ticket. Les tests précèdent le code qu’ils couvrent.

**Organization**: Une phase par scénario. US3 s’appuie sur la projection commune de la phase 2.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: fichiers distincts, aucune dépendance sur une tâche inachevée
- **[Story]**: US1, US2, US3, US4

## Phase 1: Setup

**Purpose**: Verrouiller le périmètre sans nouvelle dépendance

- [x] T001 Confirmer qu’aucune dépendance n’est ajoutée à `Cargo.toml` et que `specs/GH-134-align-activity-logs/quickstart.md` exclut `github_contract` et `ntfy_http_contract`

---

## Phase 2: Foundational

**Purpose**: Règles communes de chronologie (FR-003, FR-004, FR-005, FR-009)

**⚠️ CRITICAL**: Les scénarios d’adaptateurs s’appuient sur `fold_activity`

- [x] T002 Implémenter `coalesce_activity`, `apply_activity` et `fold_activity` puis les utiliser dans `Issue::push_activity` de `src/dashboard.rs` : même catégorie et même libellé, statut absent ou `running` vers `completed` ou `failed` ; réflexion `running` prolongée (texte identique ou préfixe, ellipse finale ignorée) ; message consécutif de même libellé non empilé ; tampon `MAX_ACTIVITY_STEPS` = 50 inchangé
- [x] T003 Ajouter les tests unitaires de ces transitions, des pensées distinctes, des messages différents et du tampon qui ne s’évince pas lors d’une mise à jour sur place dans `src/dashboard.rs`

**Checkpoint**: La projection est testable sans adaptateur

---

## Phase 3: User Story 1 — Réflexion Grok (Priority: P1) 🎯 MVP

**Goal**: Une réflexion Grok diffusée en plusieurs fragments n’occupe qu’une ligne close

**Independent Test**: Scénario `thinking_stream` de `tests/grok_contract.rs`

- [x] T004 [US1] Ajouter le scénario `thinking_stream` dans `tests/fixtures/fake_grok.sh` et les assertions de chronologie (texte accumulé, troncature à 200 caractères, statut `completed`, zéro libellé « Réflexion » sans texte, pensées successives distinctes) dans `tests/grok_contract.rs`
- [x] T005 [US1] Accumuler les deltas `thinking` (tampon d’au plus 8 192 caractères) et clore en `completed` sans repli « Réflexion » dans `src/adapters/grok.rs`

**Checkpoint**: SC-001

---

## Phase 4: User Story 2 — Compte rendu Grok (Priority: P1)

**Goal**: Le dernier message d’assistant est le compte rendu, sans second message ni collage

**Independent Test**: Scénarios `thinking_stream` et `transitions` de `tests/grok_contract.rs`

- [x] T006 [US2] Couvrir deux messages d’assistant suivis d’un `result` recollé, et un `result` sans message d’assistant, dans `tests/fixtures/fake_grok.sh` et `tests/grok_contract.rs` ; ajuster le scénario `activity` pour le compte rendu issu de l’assistant
- [x] T007 [US2] Mémoriser le dernier message `assistant` non vide et, sur `result`, ne pas réémettre un `message` tout en préférant ce texte pour `turn_summary` dans `src/adapters/grok.rs` (repli `result.result` uniquement sans message d’assistant ; erreur explicite conservée en `lifecycle` / `failed`)

**Checkpoint**: SC-002

---

## Phase 5: User Story 3 — Une action, une ligne (Priority: P1)

**Goal**: Commande, fichier et outil au libellé stable ne doublonnent pas pour les quatre agents

**Independent Test**: Chronologie repliée de chaque contrat

- [x] T008 [P] [US3] Ajouter le scénario `transitions` (commande, fichier, outil en échec, libellés stables et consécutifs) dans `tests/fixtures/fake_grok.sh` et l’assertion `fold_activity` dans `tests/grok_contract.rs`
- [x] T009 [P] [US3] Ajouter le scénario `transitions` dans `tests/fixtures/fake_claude.sh` et l’assertion `fold_activity` dans `tests/claude_contract.rs`
- [x] T010 [P] [US3] Ajouter le scénario `transitions` dans `tests/fixtures/fake_antigravity.sh` et l’assertion `fold_activity` dans `tests/antigravity_contract.rs`
- [x] T011 [P] [US3] Ajouter des paires début/fin au libellé identique, une réflexion qui se prolonge et une réflexion distincte dans `tests/fixtures/fake_app_server.sh`, puis les assertions dans `tests/codex_contract.rs` sans modifier le décodage de `src/adapters/codex.rs`

**Checkpoint**: SC-003

---

## Phase 6: User Story 4 — Messages de fin de tour (Priority: P2)

**Goal**: Claude et Antigravity ne republient pas un résultat identique au message déjà montré

**Independent Test**: Résultat identique puis résultat différent

- [x] T012 [P] [US4] Assert les statuts Claude (`message` terminé, `thinking` en cours) et l’absence de second message lorsque le résultat reprend le dernier texte dans `tests/claude_contract.rs` et `tests/fixtures/fake_claude.sh`
- [x] T013 [US4] Aligner les statuts des blocs `assistant` et omettre le `message` de `result` en cas de texte identique après `sanitize_turn_summary` dans `src/adapters/claude.rs`, en conservant le compte rendu
- [x] T014 [P] [US4] Assert qu’Antigravity n’ajoute pas un second message lorsque `result` reprend la réponse `DONE`, et qu’un texte différent reste visible, dans `tests/antigravity_contract.rs` et `tests/fixtures/fake_antigravity.sh`
- [x] T015 [US4] Mémoriser le texte publié au `DONE` de `agent_response` et omettre le `message` de `result` lorsque `sanitize_turn_summary` coïncide dans `src/adapters/antigravity.rs`

**Checkpoint**: SC-004

---

## Phase 7: Polish

**Purpose**: Documentation et vérification

- [x] T016 Décrire le regroupement des statuts, de la réflexion et des messages de fin de tour dans `docs/dashboard.md` et renvoyer à ce comportement pour Grok dans `docs/cli-agents.md`
- [x] T017 Exécuter la commande de `specs/GH-134-align-activity-logs/quickstart.md`

---

## Dependencies

- T002 bloque T003 et tous les `fold_activity` des contrats
- T004 bloque T005 ; T006 bloque T007 ; T005 et T007 touchent `src/adapters/grok.rs` en séquence
- T008–T011 dépendent de T002 et peuvent avancer en parallèle
- T012 bloque T013 ; T014 bloque T015 ; T012 et T014 sont parallèles
- T016 et T017 après l’implémentation

## Parallel example

```text
T008 grok transitions | T009 claude transitions | T010 antigravity transitions | T011 codex pairs
T012 claude duplicate test | T014 antigravity duplicate test
```

## Implementation strategy

MVP : phase 2 et US1 (T002–T005). Puis US2, US3 et US4. La vérification finale est T017, sans `github_contract` ni `ntfy_http_contract`.
