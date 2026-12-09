# Tâches — Suivre les métriques des sessions Codex

**Entrées** — [Spécification](spec.md), [plan](plan.md), [modèle de données](data-model.md), [contrat des journaux](contracts/session-metrics.md) et [validation](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier la cible Spec Kit, la liste de contrôle, les règles d’ignorance dans `.gitignore` et les outils de `devenv.nix`.

## Phase 2 — Événements internes

- [X] T002 Définir dans `src/agent.rs` une mise à jour de métriques indexée par clé de tentative. Chaque compteur présent est un entier non négatif sur 64 bits. Une limite présente est un objet JSON.

## Phase 3 — US1 · Consommation de tokens (P1)

**Test indépendant** — Simuler plusieurs formes cumulatives, des valeurs répétées ou partielles, un changement de tour et une nouvelle tentative.

- [X] T003 [P] [US1] Tester les notifications cumulatives, le wrapper historique, la limite dédiée, les champs partiels et les formes ignorées pendant une requête et un tour dans `tests/codex_contract.rs` et `tests/fixtures/fake_app_server.sh` (FR-001, FR-004).
- [X] T004 [P] [US1] Tester les écarts positifs, les événements répétés et tardifs, et la nouvelle tentative à travers les journaux capturés dans `tests/orchestration.rs` (FR-002, FR-005, SC-001).
- [X] T005 [US1] Extraire les métriques validées du fil courant et les limites disponibles dans `src/adapters/codex.rs` (FR-001, FR-004).
- [X] T006 [US1] Conserver dans `src/orchestrator.rs` un maximum par champ et tentative, initialisé à zéro et conservé entre les tours, et trois cumuls de tokens saturés à la capacité de leur type. Publier les compteurs dans les journaux structurés (FR-002, FR-005).

## Phase 4 — US2 · Durée et limites de débit (P1)

**Test indépendant** — Contrôler l’horloge pendant une fin normale et une annulation, et mettre à jour la limite deux fois.

- [X] T007 [US2] Tester les temps actifs et terminés, la fin répétée et la conservation de la dernière limite dans `tests/orchestration.rs` (FR-003, FR-004, FR-005, SC-002, SC-003).
- [X] T008 [US2] Relever dans `src/agent.rs` et `src/orchestrator.rs` les instants monotones de lancement et de fin du worker, puis cumuler les durées et retenir le dernier objet de limite reçu. Publier les valeurs dans les journaux (FR-003, FR-004, FR-005).

## Phase 5 — Documentation et validation

- [X] T009 Relier le contrat des journaux depuis `README.md` et relire le résultat selon `specs/009-codex-session-metrics/spec.md`, `plan.md` et `tasks.md`.
- [X] T010 Vérifier le formatage et exécuter les contrôles de `specs/009-codex-session-metrics/quickstart.md` conformément au workflow GH-11. Consigner toute vérification reportée.

## Dépendances

La préparation et les événements internes précèdent les deux scénarios. Les tests de T003 et T004 touchent des fichiers distincts et peuvent être préparés ensemble avant T005 et T006. US2 réutilise la collecte de T005 et les journaux de T006. T007 et T008 se suivent. Les deux scénarios P1 sont requis pour GH-11.
