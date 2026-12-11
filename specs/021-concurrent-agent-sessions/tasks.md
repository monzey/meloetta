# Tâches — Sessions concurrentes avec des limites par état

## Phase 1 — Préparation

- [X] T001 Vérifier les cibles Cargo et les prérequis locaux décrits dans `specs/021-concurrent-agent-sessions/quickstart.md` et `.github/workflows/nix.yml`.

## Phase 2 — Configuration commune

- [X] T002 Tester la valeur par défaut, le repli, les entrées invalides et les clés équivalentes dans `tests/workflow.rs`. Expliciter le plafond historique dans les scénarios qui en dépendent dans `tests/orchestration.rs` et `src/adapters/github/publish/tests.rs`.
- [X] T003 Charger les plafonds dans `src/workflow.rs`. Le plafond global et les valeurs par état sont des entiers strictement positifs. Le global vaut 10 par défaut. Normaliser les clés, ignorer les entrées invalides et prendre le plus petit plafond des entrées équivalentes (FR-001).

## Phase 3 — US1 · Premiers lancements (P1)

**Test indépendant** — Remplir les plafonds avec des candidats incluant un doublon. Réconcilier un
changement d’état, puis observer une admission et le tableau de bord.

- [X] T004 [US1] Tester les plafonds au lancement, la libération, la déduplication, les transitions réconciliées, le rechargement et l’affichage dans `tests/orchestration.rs` (FR-002 à FR-004, FR-006, SC-001 et SC-002).
- [X] T005 [US1] Gérer le registre par clé de tentative, réconcilier les tickets et admettre les candidats distincts selon les deux plafonds dans `src/orchestrator.rs` (FR-002 à FR-004).
- [X] T006 [US1] Projeter toutes les tentatives et cumuler les durées dans `src/dashboard.rs` et `src/orchestrator.rs` (FR-006).

## Phase 4 — US2 · Arrêts et relances (P2)

**Test indépendant** — Arrêter une tentative, garder une autre active, puis vérifier le report et
la reprise ciblée d’une relance lorsque le plafond bloquant est libéré.

- [X] T007 [US2] Tester la saturation des relances aux deux plafonds, l’arrêt indépendant, les événements obsolètes et l’arrêt du service dans `tests/orchestration.rs` (FR-002 à FR-005, SC-002 et SC-003).
- [X] T008 [US2] Appliquer le contrôle de capacité aux relances et cibler l’arrêt, la fin et les événements de chaque tentative dans `src/orchestrator.rs` (FR-002 à FR-005).

## Phase 5 — Documentation et validation

- [X] T009 Documenter les plafonds et le décompte dans `README.md` (FR-001 à FR-003).
- [X] T010 Vérifier le diff contre `specs/021-concurrent-agent-sessions/spec.md` et lancer les contrôles de `specs/021-concurrent-agent-sessions/quickstart.md`.

## Dépendances et stratégie

Le chargement des plafonds précède US1. Le registre d’US1 permet ensuite les scénarios d’US2.
Le travail peut être livré dès que les deux scénarios passent. Les tests précèdent les changements
de comportement correspondants. La rédaction opérateur peut être préparée séparément de la
validation du code.
