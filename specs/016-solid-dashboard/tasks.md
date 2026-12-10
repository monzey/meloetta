# Tâches — Migration du tableau de bord vers Solid

Entrées — [spécification](spec.md), [plan](plan.md), [guide de validation](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier la copie GH-38, la cible de `.specify/feature.json` et les exclusions de `.gitignore`.

## Phase 2 — Dépendances

- [X] T002 Remplacer Svelte et Ark UI par Solid et son plugin dans `dashboard/package.json`, `dashboard/package-lock.json` et `dashboard/vite.config.js`. Vérifier l’installation verrouillée (FR-006).

## Phase 3 — Activité en direct (US1)

Test indépendant — Diffuser un instantané complet, couper le flux puis rétablir l’alimentation.

- [X] T003 [US1] Exécuter le test existant de `dashboard/src/live.test.js` et couvrir le repli si l’instantané HTTP échoue (FR-001).
- [X] T004 [US1] Monter `dashboard/src/App.jsx` depuis `dashboard/src/main.js` et retirer `dashboard/src/App.svelte`. Reprendre le transport, les états, les compteurs, les listes et le rafraîchissement chaque seconde. Nettoyer la connexion et le minuteur au démontage (FR-001, FR-002).

## Phase 4 — Examen des tickets (US2)

Test indépendant — Afficher un résultat avec PR puis ouvrir son commit au clavier avant une mise à jour.

- [X] T005 [US2] Porter les détails des tickets et de la CI dans `dashboard/src/App.jsx`. Conserver les lignes par `issue_id`, les régions nommées et le panneau natif du commit, en reprenant `dashboard/src/style.css` (FR-003, FR-004).
- [X] T006 [US2] Terminer la vérification du frontend compilé décrite dans `specs/016-solid-dashboard/quickstart.md` en ouvrant et fermant le détail au clavier dans un navigateur (SC-002). Les scénarios de connexion, horloge, listes, bascules/transitions et persistance du détail au clavier (`Entrée`/`Espace`) ont été vérifiés dans Chromium headless (SC-001, SC-002).

## Phase 5 — Distribution (US3)

Test indépendant — Vérifier dans le binaire les ressources référencées dans le document HTML.

- [X] T007 [US3] Compiler `dashboard/dist` puis vérifier les réponses du serveur avec les tests Cargo, dont le test des ressources de `src/dashboard.rs` produit à partir de `build.rs` (FR-005).
- [X] T008 [P] [US3] Vérifier la liste de sources et le verrou npm traités par `package.nix`, puis exécuter `nix build` comme dans `.github/workflows/nix.yml` (FR-006, SC-003).

## Phase 6 — Relecture

- [X] T009 Mettre à jour la documentation du frontend dans `README.md` et relire le diff de `dashboard/` et les vérifications selon `specs/016-solid-dashboard/spec.md`.

## Phase 7 — Fusion avec `main` (métriques multi-agents #39)

- [X] T010 [US1] Fusionner `origin/main` sans rebase, supprimer les fichiers Svelte résiduels (`dashboard/src/App.svelte`, `dashboard/src/Metrics.svelte`), porter les métriques globales, par agent et par tentative active dans `dashboard/src/Metrics.jsx` et `dashboard/src/App.jsx`, et adapter `dashboard/src/metrics.test.js` au rendu Solid SSR (FR-002, FR-004, FR-006).
- [X] T011 [US3] Relancer `npm --prefix dashboard ci`, `npm --prefix dashboard test`, `npm --prefix dashboard run build`, `cargo test --locked` et `nix build`, puis vérifier le rendu du frontend compilé avec les métriques multi-agents (FR-005, FR-006, SC-001, SC-002, SC-003).

## Dépendances et ordre d’exécution

Préparation → dépendances → activité en direct → examen des tickets → distribution → relecture → fusion avec `main`. US1 valide la base réactive. US2 complète la parité opérateur et US3 valide la livraison. Après le frontend, les deux vérifications de distribution peuvent s’exécuter en parallèle dans des environnements indépendants.

## Résultat des vérifications locales

- `npm --prefix dashboard ci`, `npm --prefix dashboard test` (3/3 : `live.test.js` et `metrics.test.js`) et `npm --prefix dashboard run build` réussissent.
- Les scénarios du frontend compilé décrits dans `specs/016-solid-dashboard/quickstart.md` (chargement initial, bascule en direct, métriques globales, par agent et par tentative active incluant compteurs partiels/absents, ticks chaque seconde sur les durées, régions nommées, ouverture/fermeture du détail du commit au clavier avec `Entrée` et `Espace`, maintien de l’état ouvert et mise à jour du commit lors d’un nouvel instantané, reconnexion SSE et états vides) réussissent dans Chromium headless sans exception.
- `cargo test --locked` réussit intégralement (101 tests passés, incluant `built_dashboard_and_assets_are_served_on_the_api_origin` avec les ressources compilées et `github_contract`).
- `nix build` réussit avec `importNpmLock` sur `dashboard/package-lock.json` et `./result/bin/meloetta --help` répond correctement.
