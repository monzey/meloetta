# Tasks: Pipeline de tests et de vérification

**Input**: Design documents from `/specs/GH-122-ci-verification/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/ci-pipeline.md, quickstart.md

**Tests**: Les contrats et le smoke sont exigés par la spécification.

**Organization**: Une phase par scénario, après les corrections de fond.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

**Purpose**: Outils de lint et d’audit, sans élargir le paquet Nix au navigateur.

- [X] T001 Ajouter `@biomejs/biome`, `dashboard/biome.json`, les scripts `lint` et `audit`, `dashboard/scripts/audit.mjs` et `dashboard/audit-exceptions.json` dans `dashboard/package.json`
- [X] T002 [P] Ajouter `deny.toml` à la racine avec `advisories.ignore` limité aux tables `{ id, reason }`
- [X] T003 [P] Créer `dashboard/e2e/package.json`, son verrou et `dashboard/e2e/playwright.config.js` sans l’ajouter au graphe de `package.nix`

## Phase 2: Foundational

**Purpose**: Corriger les écarts qui feraient échouer le formatage et Clippy.

- [X] T004 Appliquer `cargo fmt` et corriger les avertissements `clippy::cloned_ref_to_slice_refs` dans `src/adapters/github/publish/tests.rs`, ainsi que tout autre avertissement `--all-targets` dans les sources concernées, dont `src/adapters/codex.rs` et `clippy::large_enum_variant` sur `WorkflowTracker`

## Phase 3: User Story 1 — Refuser une modification non conforme (P1)

**Goal**: Le workflow de vérification échoue sur le format, Clippy, le lint JS et une vulnérabilité non justifiée.

**Independent Test**: `tests/ci_contract.rs` vérifie la présence des commandes et la forme des exceptions.

- [X] T005 [US1] Écrire le contrat des commandes de lint et d’audit dans `tests/ci_contract.rs`
- [X] T006 [US1] Ajouter les jobs ou étapes `cargo +stable fmt --check`, `cargo +stable clippy --all-targets --locked -- -D warnings`, `npm --prefix dashboard run lint`, `cargo deny check advisories` et `npm --prefix dashboard run audit` dans `.github/workflows/nix.yml`

## Phase 4: User Story 2 — Vérifier le tableau de bord embarqué (P1)

**Goal**: La publication teste et compile le tableau de bord avant Cargo, et le test d’embarquement vérifie les fichiers servis.

**Independent Test**: `tests/release_contract.rs` et le test `built_dashboard_and_assets_are_served_on_the_api_origin`.

- [X] T007 [US2] Étendre `tests/release_contract.rs` pour exiger `npm --prefix dashboard ci`, `npm --prefix dashboard test` et `npm --prefix dashboard run build` avant `cargo +stable test --locked`
- [X] T008 [US2] Réordonner `.github/workflows/release.yml` selon ce contrat
- [X] T009 [US2] Faire échouer `built_dashboard_and_assets_are_served_on_the_api_origin` dans `src/dashboard.rs` lorsque `ASSETS` est vide, et vérifier le HTML et les ressources sinon

## Phase 5: User Story 3 — Exercer les deux suites dans Nix (P2)

**Goal**: `nix build` et `nix flake check` exécutent les tests Rust et les tests du tableau de bord.

**Independent Test**: `tests/ci_contract.rs` sur `package.nix` et `flake.nix`.

- [X] T010 [US3] Ajouter dans `tests/ci_contract.rs` la présence de `npm --prefix dashboard test` dans `package.nix` et de `checks` dans `flake.nix`
- [X] T011 [US3] Exécuter `npm --prefix dashboard test` dans `preCheck` de `package.nix` et exposer `checks.<système>.meloetta` dans `flake.nix`

## Phase 6: User Story 4 — Parcourir le tableau de bord (P2)

**Goal**: Un navigateur charge le binaire, voit « En direct », ouvre un détail et demande une relance.

**Independent Test**: `dashboard/e2e/smoke.spec.js` et son étape dans `nix.yml`.

- [X] T012 [US4] Écrire `dashboard/e2e/smoke.spec.js` selon `contracts/ci-pipeline.md`
- [X] T013 [US4] Ajouter le job `e2e` dans `.github/workflows/nix.yml` et ignorer les rapports Playwright dans `.gitignore`

## Phase 7: User Story 5 — Documenter les cibles (P2)

**Goal**: `WORKFLOW.md` cite exactement les cibles et leurs contraintes de socket.

**Independent Test**: `tests/ci_contract.rs` compare la commande documentée.

- [X] T014 [US5] Mettre à jour la section `## Vérifications` de `WORKFLOW.md` et verrouiller son texte dans `tests/ci_contract.rs`

## Phase 8: Polish

- [X] T015 Exécuter les commandes de `specs/GH-122-ci-verification/quickstart.md` qui ne lient pas de socket et relire le diff

## Dependencies & Execution Order

- T001, T002 et T003 peuvent démarrer ensemble. T004 bloque Clippy.
- US1 dépend de T001, T002 et T004. US2 est indépendante. US3 dépend de T001 pour le verrou npm seulement si Biome change le lock, pas du test d’embarquement.
- US4 dépend de T003 et du build Vite. US5 peut suivre l’ajout de `ci_contract`.
- T015 est le dernier contrôle.

## Parallel Example: User Story 1

```bash
Task: "Écrire tests/ci_contract.rs pour les commandes de nix.yml"
Task: "Ajouter deny.toml"
```

## Implementation Strategy

MVP : US1 et US2, qui ferment les faux succès et les écarts statiques. US3, US4 et US5 complètent Nix, le navigateur et la documentation. Chaque story reste vérifiable par son contrat sans lancer `github_contract`.

## Notes

- Ne pas lancer `nix build` ni `cargo test --locked` sans sélection de cibles dans cette copie.
- Marquer les tâches `[X]` au fur et à mesure.
