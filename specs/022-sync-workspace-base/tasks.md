# Tâches — Synchroniser la base des nouvelles copies

## Préparation

- [X] T001 Vérifier les prérequis, les règles Symphony et le ciblage de `.specify/feature.json` et de `specs/022-sync-workspace-base/`.

## Fondations

- [X] T002 Définir l’opération hôte facultative et son test de classification d’erreur dans `src/workspace.rs` et `tests/orchestration.rs`.

## US1 — Démarrer depuis la base publiée

Vérification indépendante. Créer une copie depuis une source en retard, puis comparer le SHA, l’arbre et les environnements vus pendant la préparation.

- [X] T003 [US1] Tester une base distante en avance, une branche contenant un slash, l’isolation avec un jeton factice et le calcul des commits locaux dans `src/adapters/github/publish/tests.rs`.
- [X] T004 [US1] Récupérer la branche dans un dépôt nu privé et l’importer sans transmettre le jeton à la copie dans `src/adapters/github/publish.rs`.
- [X] T005 [US1] Activer l’opération avant les hooks, filtrer les variables réservées à l’hôte et conserver la référence de départ dans `src/main.rs`, `src/workspace.rs` et `src/adapters/mod.rs`.

## US2 — Conserver le travail à la reprise

Vérification indépendante. Modifier une copie et rendre la base distante indisponible avant de la reprendre. Créer aussi une copie avec le publisher désactivé.

- [X] T006 [US2] Couvrir les commits et fichiers conservés à la reprise et la création sans publication dans `src/adapters/github/publish/tests.rs`.
- [X] T007 [US2] Garder le retour immédiat des copies existantes et le clonage historique sans synchronisation dans `src/workspace.rs`.

## US3 — Reprendre après une indisponibilité distante

Vérification indépendante. Faire échouer la première récupération, vérifier le délai et l’absence de lancement, puis laisser réussir la suivante.

- [X] T008 [US3] Couvrir le nettoyage sur un fetch en échec, le motif, les journaux, le délai, l’annulation, la reprise nominale et la désactivation de la publication avant relance dans `src/adapters/github/publish/tests.rs` et `tests/orchestration.rs`.
- [X] T009 [US3] Acheminer l’erreur `workspace_base_sync_failed` vers la relance temporaire et appliquer l’opération de la configuration courante dans `src/workspace.rs` et `src/orchestrator.rs`.

## Finition

- [X] T010 Actualiser `README.md` et le commentaire de la source dans `WORKFLOW.md`.
- [X] T011 Relire les critères du [contrat](contracts/workspace-base.md), exécuter les contrôles du [guide](quickstart.md) et vérifier le diff.

## Dépendances

T001 précède les tests et la modification des fichiers de production. Les cas de test sur la création, la reprise et l’échec Git partagent un fixture et se rédigent ensemble. Le test du backoff dans `tests/orchestration.rs` et la documentation peuvent être préparés indépendamment. L’opération et son branchement précèdent la classification intégrée des échecs. Les contrôles finaux couvrent les trois scénarios.

## Stratégie

Établir la création distante avec US1 comme premier incrément. Vérifier la réutilisation et la relance avant publication.
