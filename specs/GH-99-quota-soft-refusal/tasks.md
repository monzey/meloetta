# Tasks: Quota malgré un refus headless

**Input**: Design documents from `/specs/GH-99-quota-soft-refusal/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Demandés par la spécification et la constitution (comportement observable).

**Organization**: Une phase par scénario. Les deux scénarios touchent les mêmes fichiers et s’enchaînent.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

**Purpose**: Vérifier le cadre existant avant d’écrire le classement.

- [x] T001 Vérifier la copie de travail et les sections Symphony 8.4 et 17.4 dans `SPEC.md`

---

## Phase 2: Foundational

**Purpose**: S’appuyer sur la bascule déjà en place. Aucune nouvelle dépendance.

- [x] T002 Confirmer, sans le modifier, que `Outcome::QuotaExhausted` suspend l’agent et reprend le ticket sans délai de relance dans `src/orchestrator.rs`

**Checkpoint**: Le défaut à corriger est limité au classement du tour Antigravity.

---

## Phase 3: User Story 1 — Poursuivre après un quota masqué par un refus (Priority: P1)

**Goal**: Un quota explicite et un refus headless du même tour deviennent un quota, avec l’échéance, et la bascule part de ce résultat.

**Independent Test**: Le faux Antigravity qui annonce « Individual quota reached. Resets in … » et termine par `PERMISSION_DENIED` ou un soft-refus produit un quota daté. L’orchestration lance l’agent suivant dans la même copie et les vues indiquent `agent_quota_exhausted`.

### Tests for User Story 1

- [x] T003 [US1] Ajouter les tours mixtes (diagnostic avec échéance, résultat, erreur structurée sans échéance, formule de quota dans le refus d’outil) dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs`

### Implementation for User Story 1

- [x] T004 [US1] Faire primer le quota explicite sur le refus headless, reconnaître `soft-denying` et conserver l’échéance dans `src/adapters/antigravity.rs`
- [x] T005 [US1] Vérifier dans `tests/orchestration.rs` que le résultat du faux Antigravity déclenche la bascule immédiate et que les vues indiquent le quota, l’agent suspendu et l’échéance

**Checkpoint**: US1 est démontrable sans changer l’ordre des agents.

---

## Phase 4: User Story 2 — Laisser un refus seul définitif (Priority: P1)

**Goal**: Un refus ou une authentification sans quota gagnant reste définitif. Une erreur d’outil ordinaire reste temporaire. Le refus seul ne bascule pas.

**Independent Test**: Le même soft-refus sans quota produit `antigravity_permission_denied` et n’enchaîne pas l’agent suivant. L’authentification et l’erreur d’outil ordinaire conservent leur issue.

### Tests for User Story 2

- [x] T006 [US2] Couvrir le soft-refus seul et l’erreur d’outil ordinaire dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs`, puis vérifier dans `tests/orchestration.rs` que le résultat du faux Antigravity sur refus seul bloque le ticket

**Checkpoint**: US1 et US2 passent ensemble. Les contrats d’authentification existants restent verts.

---

## Phase 5: Polish

**Purpose**: Contrôle du diff et de la commande prévue.

- [x] T007 Exécuter la commande de `specs/GH-99-quota-soft-refusal/quickstart.md` et relire le diff contre `spec.md`

---

## Phase 6 — Reprise après l’échec CI

- [x] T008 Reproduire la perte de `attempt_finished` pendant un test parallèle et utiliser la capture de journal partagée avec des tickets propres au test dans `tests/orchestration.rs`
- [x] T009 Couvrir le quota et le refus dans un même champ d’erreur d’outil et le quota parmi les champs d’un résultat dans `src/adapters/antigravity.rs`, `tests/antigravity_contract.rs` et `tests/fixtures/fake_antigravity.sh`
- [x] T010 Vérifier l’échéance exacte dans `tests/orchestration.rs` et rejouer les contrôles de `specs/GH-99-quota-soft-refusal/quickstart.md`

## Dependencies & Execution Order

### Phase Dependencies

- Setup (T001) puis fondation (T002) avant les scénarios.
- US1 : T003 avant T004. T005 après T004, car il consomme le résultat classé.
- US2 : T006 après T004, mêmes fichiers que T003.
- Polish (T007) après T005 et T006.
- Reprise (T008 et T009) après T007. T010 valide les deux retouches.

### User Story Dependencies

- US1 est le MVP. US2 verrouille les non-régressions sur le même classement.
- Les deux scénarios ne sont pas parallèles : `src/adapters/antigravity.rs` et les fixtures sont partagés.

### Parallel Opportunities

- Aucune tâche `[P]`. Les fichiers de test et l’adaptateur se recouvrent.

---

## Parallel Example: User Story 1

```text
T003 puis T004 puis T005, dans cet ordre.
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. T001 et T002.
2. T003, T004, T005.
3. Arrêter si le quota daté et la bascule ne sont pas obtenus.

### Incremental Delivery

1. US1 livre la bascule manquante.
2. US2 confirme que le refus seul, l’authentification et l’erreur d’outil ne changent pas.
3. T007 rejoue la suite locale sans socket.

---

## Notes

- Pas de changement de `agent.kind`, de `agent.fallback`, de l’orchestrateur ni du tableau de bord.
- Une formule de quota dans une erreur d’outil ordinaire ne devient pas un quota.
- L’authentification continue de l’emporter sur un quota du même tour.
