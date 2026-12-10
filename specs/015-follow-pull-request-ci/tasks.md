# Tâches — Suivre la CI des PR (GH-32)

## Phase 1 — Préparation

- [X] T001 Vérifier la copie, les conventions et la sélection de `specs/015-follow-pull-request-ci/spec.md`.

## Phase 2 — Fondations

- [X] T002 Relier la publication vérifiée et le résultat de suivi à l’orchestrateur, avec numéro et lien de PR, SHA Git complet et « état `unknown`, `pending`, `success` ou `failed`, horodatage RFC 3339 dans la projection et lien public facultatif du run » dans `src/agent.rs`, `src/main.rs`, `src/adapters/github/publish.rs` et `src/adapters/github/publish/session.rs`.

## Phase 3 — US1 — Observer sans occuper un créneau

**Test indépendant** — Run absent puis en cours, avec un deuxième ticket actif et sans nouvelle tentative du premier.

- [X] T003 [US1] Couvrir le créneau libre, l’absence de relance, le retrait d’éligibilité, le changement de configuration et la projection du lien et de l’horodatage dans `tests/orchestration.rs`.
- [X] T004 [US1] Ajouter la « réservation unique par ticket, date de prochain contrôle et nombre d’erreurs consécutives » dans `src/orchestrator.rs` et protéger le contexte de configuration dans `src/workflow.rs`.
- [X] T005 [US1] Projeter l’état, l’heure et le lien public facultatif depuis `src/dashboard.rs` et l’afficher dans `dashboard/src/App.svelte`.

## Phase 4 — US2 — Remettre en revue après réussite

**Test indépendant** — Une réussite du bon SHA provoque une transition unique. Un changement de SHA empêche toute mutation issue du résultat précédent.

- [X] T006 [US2] Couvrir la réussite répétée, la revalidation du SHA, la portée du run et la remise rejouable dans `tests/orchestration.rs` et `src/adapters/github/publish/tests.rs`.
- [X] T007 [US2] Réutiliser la vérification et les mutations de remise dans `src/adapters/github/publish/review.rs`, puis libérer ou réorienter la réservation dans `src/orchestrator.rs`.

## Phase 5 — US3 — Reprendre après échec définitif

**Test indépendant** — Une erreur temporaire préserve l’observation. Un échec du workflow planifie une reprise avec son SHA et son lien.

- [X] T008 [US3] Couvrir le backoff, les limites API et la présence du contexte d’échec dans `src/adapters/github/publish/tests.rs` et `tests/orchestration.rs`.
- [X] T009 [US3] Appliquer les temporisations dans `src/adapters/github.rs` et `src/adapters/github/publish.rs`. Conserver l’observation en cas d’erreur et transmettre le « SHA Git complet et lien public du run en échec » via `src/orchestrator.rs`.

## Phase finale — Validation

- [X] T010 Mettre à jour `README.md` et `WORKFLOW.md`, confronter le diff à `specs/015-follow-pull-request-ci/spec.md` et exécuter les contrôles de `specs/015-follow-pull-request-ci/quickstart.md`.

## Dépendances et ordre d’exécution

Préparation → fondations → US1 → US2 → US3 → validation. Dans chaque phase, écrire les tests avant l’implémentation correspondante. Les assertions d’adaptateur et d’orchestration peuvent être écrites indépendamment lorsqu’elles utilisent l’interface des fondations. Les tâches d’intégration qui partagent les mêmes fichiers sont séquentielles.

## Stratégie

Établir d’abord l’observation hors créneau. Ajouter la remise, puis la reprise avec le diagnostic d’échec. La livraison exige les trois parcours.
