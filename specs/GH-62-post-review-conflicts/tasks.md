# Tâches — GH-62

## Phase 1 — Préparation

- [X] T001 Vérifier les règles de réservation et de reprise dans `SPEC.md` et les parcours de GH-42 dans `src/orchestrator.rs`.

## Phase 2 — Fondations

- [X] T002 Ajouter les interfaces internes de découverte, de contrôle et de réactivation dans `src/agent.rs` et de lecture du ticket dans `src/tracker.rs`.

## Phase 3 — US1 Reprendre une PR devenue conflictuelle

**Test indépendant** — Simuler la fusion d’une PR tandis qu’une seconde PR en revue devient conflictuelle, puis vérifier sa reprise et la nouvelle remise.

- [X] T003 [P] [US1] Tester le périmètre, la conversion en brouillon et le contrôle du nouveau SHA dans `src/adapters/github/publish/tests.rs` (FR-001, FR-002, FR-004, SC-002).
- [X] T004 [P] [US1] Tester le scénario de deux PR, l’attente GitHub et la reprise après une panne ou un redémarrage dans `tests/orchestration.rs` (FR-001 à FR-005, SC-001 à SC-003).
- [X] T005 [US1] Implémenter la lecture paginée des PR et les contrôles d’identité, la recherche d’issue, le rétablissement du label et la conversion dans `src/adapters/github/publish/review.rs`, `src/adapters/github.rs` et `src/main.rs` (FR-001, FR-002, FR-004).
- [X] T006 [US1] Réutiliser la synchronisation, la relance persistée et la réservation par ticket dans `src/orchestrator.rs` et `src/orchestrator/recovery.rs` (FR-002 à FR-005).

## Phase 4 — Validation et documentation

- [X] T007 Documenter le suivi et exécuter les vérifications de `specs/GH-62-post-review-conflicts/quickstart.md` après la mise à jour de `README.md`.

## Dépendances

T001 précède T002. Après T002, les deux tâches de test peuvent être préparées en parallèle. T005 et T006 rendent ces tests exécutables. T007 vérifie le scénario complet. US1 constitue le périmètre de la livraison.
