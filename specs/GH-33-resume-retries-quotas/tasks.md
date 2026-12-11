# Tâches — Reprendre les relances et délais de quota après redémarrage

## Préparation

- [X] T001 Vérifier les outils et le périmètre en suivant `specs/GH-33-resume-retries-quotas/quickstart.md`.

## Fondations

- [X] T002 Ajouter le stockage atomique privé dans `src/orchestrator/recovery.rs` et le raccorder à la racine validée dans `src/workspace.rs`. Contrainte de l’instantané « Version connue, listes indépendantes de relances et de quotas. »

## US1 — Retrouver les échéances

- [X] T003 [US1] Tester les relances futures, l’ordre des relances échues et un quota futur dans `tests/orchestration.rs`.
- [X] T004 [US1] Enregistrer et restaurer les délais avant le premier cycle dans `src/orchestrator.rs` et `src/orchestrator/recovery.rs`. Contraintes « tentative entière non négative, échéance UTC valide, motif non vide » et « Agent connu, échéance UTC valide. Seules les suspensions futures sont restaurées. »

Test indépendant — Redémarrer avec des échéances différentes et observer le premier cycle et les tentatives suivantes.

## US2 — Réconcilier la reprise avec le routage courant

- [X] T005 [US2] Tester le retrait, la fermeture, le changement de périmètre, l’erreur temporaire et un état partiel avec une référence inutilisable dans `tests/orchestration.rs`.
- [X] T006 [US2] Vérifier le périmètre et le tracker avant réarmement, partager la réconciliation ordinaire et consigner les raisons de rejet dans `src/orchestrator.rs`, `src/tracker.rs` et `src/adapters/github.rs`. Contraintes « Identité et périmètre non vides, référence tracker opaque et validée localement par l’adaptateur » et « chemin de copie conforme à la racine configurée ».

Test indépendant — Modifier le routage entre deux démarrages et contrôler les lancements et les copies.

## US3 — Poursuivre le travail ou la publication

- [X] T007 [US3] Tester l’interruption d’une tentative, la reprise de la même publication et le retrait d’un contexte de publication devenu incompatible dans `tests/orchestration.rs`.
- [X] T008 [US3] Enregistrer les transitions de l’étape active, restaurer le contexte compatible et projeter les diagnostics dans `src/orchestrator.rs`, `src/orchestrator/recovery.rs` et `src/dashboard.rs`. Contrainte « Agent précédent connu avec motif et étape éventuelle de publication, ou cible de revue et compteur d’erreurs, ou contexte de récupération Git/CI selon la situation. »

Test indépendant — Interrompre le travail ou le suivi de CI et observer la copie et la cible réutilisées.

## Exploitation et validation

- [X] T009 Décrire la politique de reprise et les diagnostics dans `README.md` et `SPEC.md`.
- [X] T010 Vérifier le diff, le formatage et la suite Cargo depuis `Cargo.toml`, selon `specs/GH-33-resume-retries-quotas/quickstart.md`.

## Dépendances et livraison

T001 précède T002, puis les scénarios sont livrés dans l’ordre US1, US2 et US3. Le MVP couvre US1. Les scénarios partagent l’orchestrateur et la fixture de tests, leurs modifications se font en série. La relecture de `SPEC.md` et la vérification des commandes du guide peuvent se faire en parallèle à la fin.

## Révision — Intégrer le routage de GH-56

Test indépendant — Redémarrer avec une relance future dont le ticket a acquis un bloqueur. Conserver la copie, retirer la relance enregistrée et laisser le cycle ordinaire lancer le ticket une fois le bloqueur levé.

- [X] T011 [US2] Tester la reprise d’un ticket devenu bloqué pendant l’arrêt dans `tests/orchestration.rs`.
- [X] T012 [US2] Résoudre les conflits dans `src/orchestrator.rs`, `src/adapters/github.rs` et `tests/orchestration.rs`. Conserver la validation locale de la référence et appliquer le routage courant lors des lectures du tracker.
- [X] T013 Vérifier le diff contre `main` et exécuter la sélection locale décrite dans `specs/GH-33-resume-retries-quotas/quickstart.md`.

T011 décrit la régression à couvrir avant T012. T013 vérifie leur intégration.
