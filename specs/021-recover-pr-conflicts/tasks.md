# Tâches — Reprendre une PR en conflit (GH-42)

## Phase 1 — Préparation

- [X] T001 Vérifier les retours, la copie dédiée et la sélection de `specs/021-recover-pr-conflicts/spec.md`.

## Phase 2 — Fondations

- [X] T002 Définir le résultat de conflit avec la branche configurée et le SHA de base Git complet dans `src/agent.rs`.

## Phase 3 — US1 — Distinguer conflit et attente

**Test indépendant** — Les réponses indéterminées restent en attente, le conflit confirmé arrête la recherche de CI et un SHA obsolète est rejeté.

- [X] T003 [US1] Couvrir les signaux de fusion, leur priorité et la vérification d’identité dans les parcours autonome et sur demande dans `src/adapters/github/publish/tests.rs` (FR-001, FR-006, SC-001).
- [X] T004 [US1] Classer la fusion à partir de la PR vérifiée avant la CI dans `src/adapters/github/publish/review.rs` (FR-001, FR-006).
- [X] T005 [US1] Couvrir et exposer le motif `pr_merge_conflict` dans `tests/orchestration.rs`, `src/orchestrator.rs`, `src/dashboard.rs`, `dashboard/src/labels.js` et `dashboard/src/detail.test.js` (FR-002, SC-001).

## Phase 4 — US2 — Résoudre avec la base locale

**Test indépendant** — Un fetch en échec ne lance aucun agent. Après rétablissement, la reprise fusionne une base importée et préserve l’avance rapide.

- [X] T006 [US2] Tester l’import isolé du sommet de la branche, l’échec temporaire, la préservation des refs et l’avance rapide dans `src/adapters/github/publish/tests.rs` (FR-003, FR-004, SC-002, SC-003).
- [X] T007 [US2] Réutiliser l’isolation Git authentifiée, vérifier le SHA de base observé et importer le sommet dans `refs/remotes/meloetta/<base>` depuis `src/adapters/github/publish.rs` (FR-003, FR-004).
- [X] T008 [US2] Couvrir le backoff après échec de synchronisation, le prompt partagé et la reprise de travail dans `tests/orchestration.rs` (FR-004, FR-005, SC-001, SC-002, SC-003).
- [X] T009 [US2] Relier l’import à la copie possédée par le ticket, garder le suivi avec compteur d’erreurs en cas d’échec et passer la ref importée au prompt avec `publication_only = false` dans `src/workspace.rs`, `src/agent.rs`, `src/main.rs` et `src/orchestrator.rs` (FR-003, FR-004, FR-005, FR-006).

## Phase finale — Validation

- [X] T010 Documenter la reprise et vérifier le périmètre et les tests applicables, selon `README.md`, `specs/018-dashboard-activity-git-detail/contracts/dashboard.md` et `specs/021-recover-pr-conflicts/quickstart.md` (FR-002, FR-003, FR-005, FR-006).

## Dépendances et stratégie

Préparation → fondations → US1 → US2 → validation. Les tests précèdent leur implémentation. Une fois les fondations en place, les scénarios d’adaptateur et les assertions de l’interface peuvent avancer indépendamment. Les tâches touchant le même fichier sont séquentielles. La détection avec sa projection constitue le premier incrément. La livraison exige aussi une reprise utilisable hors ligne.
