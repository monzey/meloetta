# Tâches — Charger plusieurs workflows avec leurs trackers configurés

## Phase 1 — Préparation

- [X] T001 Vérifier les conventions, le périmètre Symphony, les chemins et la suite locale dans `SPEC.md` et `quickstart.md`.

## Phase 2 — Fondations

- [X] T002 Définir « couple du dépôt et de l’identifiant opaque » et « dépôt comparé sans distinction de casse » dans `src/orchestrator/coordination.rs`.

## Phase 3 — US1 Sélectionner les tickets de chaque projet

Test indépendant : lancer deux workflows sur un tracker partagé ou deux trackers
distincts et constater les départs et les copies correspondants.

- [X] T003 [P] [US1] Tester les lanceurs historiques et les options répétées dans `tests/cli.rs` et `src/main.rs`.
- [X] T004 [US1] Tester les tickets de même numéro sur deux trackers, puis les hooks, les sources, les prompts et les destinations de publication sur un tracker partagé dans `tests/multi_workflow.rs`.
- [X] T005 [US1] Composer les fichiers et leurs adaptateurs, retirer les variables d’accès des enfants et garantir « chemin canonique unique » et « racine de copies disjointe des autres racines et sources » dans `src/main.rs`, `src/workspace.rs` et `src/orchestrator.rs`.
- [X] T006 [P] [US1] Tester les API par workflow et relier les vues dans `src/dashboard.rs`, `dashboard/src/live.js` et `dashboard/src/live.test.js`.

## Phase 4 — US2 Résoudre un routage ambigu

Test indépendant : soumettre une issue avec deux labels puis un seul et observer
l’attente, le signalement et l’admission.

- [X] T007 [US2] Tester l’ambiguïté initiale et celle observée en cours de tentative dans `tests/multi_workflow.rs`.
- [X] T008 [US2] Comparer les routes, signaler les conflits et bloquer le départ ou la relance tant que l’ambiguïté persiste dans `src/orchestrator/coordination.rs` et `src/orchestrator.rs`.

## Phase 5 — US3 Respecter un plafond commun et reprendre

Test indépendant : interrompre une tentative, changer l’ordre du chargement,
relancer au même plafond et vérifier la reprise dans le dossier initial.

- [X] T009 [US3] Tester l’exclusion, le plafond partagé et le redémarrage avec une relance ambiguë dans `tests/multi_workflow.rs`.
- [X] T010 [US3] Appliquer « au plus un workflow admis par ticket », « au plus le plafond global d’agents » et « associée au workflow et à la copie enregistrés » dans `src/orchestrator/coordination.rs` et `src/orchestrator.rs`.

## Phase 6 — Documentation et validation

- [X] T011 [P] Décrire la configuration, les permissions et les scénarios dans `README.md` et libeller les motifs d’attente dans `dashboard/src/labels.js` et `dashboard/src/labels.test.js`.
- [X] T012 Contrôler FR-001 à FR-007, la couverture de SC-001 à SC-005 et exécuter `quickstart.md`.

## Dépendances

T002 précède les scénarios. US1 établit la composition utilisée par US2 et US3.
Les tests CLI et HTTP et la documentation peuvent être préparés indépendamment.
Les tâches qui touchent `src/orchestrator.rs` sont intégrées dans l’ordre.

## Livraison par étapes

US1 vérifie le chargement, l’isolation et la compatibilité. US2 valide l’admission
par les labels. US3 complète le cycle de vie, qui doit être validé avant publication.
