# Tâches — Agent local Antigravity CLI

## Phase 1 — Préparation

- [X] T001 Vérifier les prérequis, le répertoire GH-26 et le contrat dans `specs/012-antigravity-cli/contracts/workflow.md`.

## Phase 2 — Fondations

- [X] T002 Préparer l’issue de remise locale du contrat `Agent` dans `src/agent.rs` et réutiliser la terminaison du groupe de processus dans `src/adapters/mod.rs` et `src/adapters/codex.rs`.

## Phase 3 — US1, sélectionner et exécuter

**Test indépendant** — Le workflow par défaut reste Codex. L’autre moteur reçoit le prompt et le cwd attendus, avec un diagnostic pour les configurations non prises en charge.

- [X] T003 [P] [US1] Préparer les cas de sélection, de publication et de précontrôle dans `tests/workflow.rs` et `src/main.rs`.
- [X] T004 [P] [US1] Tester le prompt, le cwd et les jetons factices dans `tests/antigravity_contract.rs` et `tests/fixtures/fake_antigravity.sh`.
- [X] T005 [US1] Valider `codex` ou `antigravity`, la valeur par défaut `codex`, le nom PATH ou chemin absolu exécutable et l’incompatibilité avec la publication dans `src/workflow.rs`, `src/main.rs` et `src/adapters/antigravity.rs`.

## Phase 4 — US2, suivre et arrêter

**Test indépendant** — Simuler un succès, des refus, une absence d’authentification, une interruption et une expiration. Contrôler les événements et les métriques par moteur.

- [X] T006 [P] [US2] Tester les événements, les diagnostics y compris à code zéro, l’annulation du groupe et la remise malgré un échec de lecture final dans `tests/antigravity_contract.rs`.
- [X] T007 [P] [US2] Vérifier le retrait, l’inactivité et les compteurs par moteur dans `tests/orchestration.rs`.
- [X] T008 [US2] Traiter le flux, les diagnostics et le délai de tentative strictement positif dans `src/adapters/antigravity.rs`.
- [X] T009 [US2] Conserver la détection réglable d’inactivité, désactivée par un délai négatif ou nul, et projeter l’activité avec l’absence de compteurs équivalents dans `src/orchestrator.rs`, `src/dashboard.rs` et `dashboard/src/App.svelte`.

## Phase 5 — US3, récupérer et reprendre

**Test indépendant** — Une remise bloque le prochain sondage et le redémarrage. Après réarmement, la même copie est réutilisée.

- [X] T010 [US3] Couvrir la remise, le redémarrage, le réarmement et la persistance des fichiers dans `tests/orchestration.rs`.
- [X] T011 [US3] Persister la remise via le fichier `.git/meloetta-local-handoff` dans une copie appartenant au ticket et bloquer l’admission tant qu’il existe dans `src/orchestrator.rs` et `src/workspace.rs`.

## Phase 6 — Validation

- [X] T012 [P] Documenter la configuration et le réarmement dans `README.md` et la recette opérateur dans `specs/012-antigravity-cli/quickstart.md`.
- [X] T013 Relire le diff, vérifier les critères et exécuter les contrôles de `specs/012-antigravity-cli/quickstart.md`.
- [X] T014 Rendre `tests/fixtures/fake_antigravity.sh` exécutable pour que `patchShebangs` le traite dans `package.nix`. Vérifier la réécriture de l’interpréteur, puis rejouer les contrôles de la phase de validation.

## Dépendances

La préparation et les fondations précèdent les stories. US1 établit la sélection et le lancement. US2 complète la gestion opérationnelle du lancement. US3 s’appuie sur la fin normale traduite par l’adaptateur. Les tests de configuration et du processus peuvent être préparés sur des fichiers distincts. La documentation peut être rédigée dès que le contrat de configuration et de reprise est défini. L’ensemble US1 à US3 constitue la première version.

## Résultat de la validation

La suite Cargo a atteint `github_contract` et ses cinq scénarios ont reçu
`Operation not permitted` à l’ouverture du socket TCP local. Toutes les
autres cibles Cargo et les doctests ont ensuite réussi, ainsi que
`cargo fmt --all -- --check`, `npm --prefix dashboard test` et
`npm --prefix dashboard run build`.

`devenv --offline shell -- cargo test --locked` échoue avant Cargo, car la
révision verrouillée de Nixpkgs manque en local et le bac à sable ne résout pas
`github.com`. Les contrôles Cargo ont utilisé la chaîne Rust locale. La recette
avec une installation Antigravity authentifiée est documentée pour l’opérateur.

En CI, Cargo et le tableau de bord ont réussi. Le build Nix ARM a échoué
sur `antigravity_contract` parce que `patchShebangs` ignorait le faux
exécutable versionné sans le droit d’exécution. Le hook Nix local a confirmé
qu’il réécrit l’interpréteur après la correction et que le script s’exécute.
Les contrôles Cargo et du tableau de bord ci-dessus ont été rejoués avec les
mêmes résultats. `nix --offline build --no-link` est bloqué localement par
l’accès au socket du démon Nix. La CI valide l’empaquetage sur les deux
architectures.
