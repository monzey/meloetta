# Tâches — Suivre les métriques de tous les agents

## Phase 1 — Préparation

- [X] T001 Vérifier la copie, la constitution, les conventions d’outillage et la cible locale de Spec Kit dans `.specify/feature.json`.

## Phase 2 — Fondations

- [X] T002 Représenter les « entiers non signés facultatifs » dans `src/agent.rs` et conserver les maxima ainsi que les écarts positifs par champ.

## Phase 3 — US1, tentative Antigravity

**Test indépendant** — Vérifier deux étapes distinctes, une étape répétée, un résultat partiel et un flux sans compteur.

- [X] T003 [US1] Couvrir les événements intermédiaires et terminaux avec et sans usage dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs` (FR-001, SC-001).
- [X] T004 [US1] Normaliser le flux d’usage par tentative dans `src/adapters/antigravity.rs` (FR-001, SC-001).

## Phase 4 — US2, comparaison et bascule

**Test indépendant** — Enchaîner Codex et Antigravity en simulant un quota épuisé. Vérifier la durée avec une horloge contrôlée et la répartition des compteurs dans l’API, le flux et le rendu.

- [X] T005 [P] [US2] Tester la bascule, les journaux de fin, l’absence d’usage, GET et SSE dans `tests/orchestration.rs` (FR-001–FR-006, SC-002–SC-003).
- [X] T006 [P] [US2] Tester le rendu des métriques et la durée active avec et sans usage dans `dashboard/src/metrics.test.js` (FR-004).
- [X] T007 [US2] Agréger les compteurs et durées par agent et attribuer les journaux dans `src/orchestrator.rs` (FR-001–FR-003, FR-005–FR-006).
- [X] T008 [US2] Publier les cumuls globaux, la ventilation et les valeurs actives dans `src/dashboard.rs` (FR-002–FR-004, FR-006).
- [X] T009 [US2] Afficher les trois niveaux de métriques et prolonger les durées actives dans `dashboard/src/App.svelte` et `dashboard/src/Metrics.svelte` (FR-004).

## Phase 5 — Documentation et validation

- [X] T010 Aligner `README.md`, `specs/009-codex-session-metrics/contracts/session-metrics.md`, `specs/011-live-dashboard/contracts/dashboard.md` et `specs/012-antigravity-cli/contracts/workflow.md` avec le contrat (FR-001–FR-006).
- [X] T011 Exécuter les contrôles de `specs/016-all-agent-metrics/quickstart.md` et relire le diff face à la spécification.

## Dépendances et livraison

T002 précède l’adaptateur et l’agrégation. Les préparations des tests Rust et Svelte de l’US2 sont indépendantes. La projection publique consomme les agrégats de l’orchestrateur, puis le front consomme cette projection. Le premier incrément vérifiable est l’adaptateur Antigravity, suivi de la projection et du rendu.
