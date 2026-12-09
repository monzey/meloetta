# Tâches — Tableau de bord local en direct

## Phase 1 — Préparation

- [X] T001 Préparer Axum, le build embarqué et la pile JavaScript dans `Cargo.toml`, `build.rs`, `dashboard/package.json` et `devenv.nix`.

## Phase 2 — Fondations

- [X] T002 Définir la projection publique, les dates UTC et les codes d’événement dans `src/dashboard.rs`.

## Phase 3 — US1, consulter l’activité

**Test indépendant** — Inspecter les instantanés actif, relance et résultat définitif avec métriques et motifs.

- [X] T003 [US1] Couvrir les projections du scénario dans `tests/orchestration.rs`.
- [X] T004 [US1] Alimenter la vue avec les transitions, la relance bornée à zéro et les métriques de `src/orchestrator.rs`.
- [X] T005 [US1] Servir la page, l’instantané, le détail et le 404 de `src/dashboard.rs`, puis afficher les données dans `dashboard/src/App.svelte`.

## Phase 4 — US2, suivre la remise en revue

**Test indépendant** — Observer la CI en cours d’une PR et vérifier que le nouveau SHA repart avec une CI inconnue.

- [X] T006 [US2] Vérifier la remontée des observations typées depuis les opérations existantes dans `src/adapters/github/publish/tests.rs`.
- [X] T007 [US2] Remonter les faits de publication et la dernière observation CI horodatée liée au SHA dans `src/agent.rs`, `src/adapters/` et `src/orchestrator.rs`. Afficher la CI inconnue dans `dashboard/src/App.svelte`.

## Phase 5 — US3, actualiser la page

**Test indépendant** — Couper le flux, faire évoluer l’état, puis recevoir le dernier instantané en se reconnectant.

- [X] T008 [P] [US3] Couvrir le flux, la reconnexion et le client lent dans les tests de `src/dashboard.rs` et `dashboard/src/live.test.js`.
- [X] T009 [US3] Publier l’état borné sur le canal Tokio et brancher le flux et le client dans `src/dashboard.rs` et `dashboard/src/live.js`.

## Phase 6 — US4, activer au besoin

**Test indépendant** — Exécuter sans listener et vérifier la priorité d’un port éphémère en CLI.

- [X] T010 [P] [US4] Tester le réglage de port et le mode désactivé dans `src/main.rs` et `tests/workflow.rs`.
- [X] T011 [US4] Ajouter le port facultatif dans `src/main.rs`, `src/workflow.rs` et `src/dashboard.rs`.

## Phase 7 — Validation

- [X] T012 [P] Documenter le lancement et la portée des observations dans `README.md`.
- [X] T013 [P] Configurer le build frontend et son emballage dans `package.nix`, `.github/workflows/nix.yml` et `.github/workflows/release.yml`.
- [X] T014 Valider le contrat, la compilation et les tests décrits dans `specs/011-live-dashboard/quickstart.md`.
- [X] T015 Couvrir dans `src/main.rs` le traitement d’une erreur d’ouverture et préserver le démarrage de l’orchestrateur. Documenter le comportement dans `README.md` et `specs/011-live-dashboard/contracts/dashboard.md`.
- [X] T016 Vérifier dans `tests/orchestration.rs` que le statut CI reste visible pendant une relance et redevient inconnu au changement de SHA.

## Dépendances

La projection commune dépend de la préparation. US1 donne une vue exploitable de l’activité. US2 et US3 enrichissent la même vue et se valident séparément. US4 ajoute l’écoute et s’intègre après les routes. Les validations de port et de reconnexion peuvent être préparées sur des fichiers distincts. Documentation et intégration de build sont indépendantes après stabilisation des commandes.

Les corrections T015 et T016 précèdent la validation finale T014.

La compilation et les tests du frontend ainsi que les tests Cargo hors `github_contract` ont réussi localement. `github_contract` reste à vérifier en CI, car le bac à sable refuse l’ouverture d’un socket TCP local.
