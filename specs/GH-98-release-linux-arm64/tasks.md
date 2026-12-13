# Tâches — Distribution statique Linux ARM64

**Documents** : [spécification](spec.md), [plan](plan.md), [validation](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier les déclencheurs, les runners et les contrôles existants dans `.github/workflows/release.yml` et `.github/workflows/nix.yml`.

## Phase 2 — Fondations

- [X] T002 Vérifier la disponibilité des outils locaux selon `specs/GH-98-release-linux-arm64/quickstart.md` et les sources de test dans `package.nix`.

## Phase 3 — US1, publier une version Linux (P1)

Test indépendant : vérifier les deux cibles et les quatre fichiers remis à la commande de publication. Les vérifications natives tournent au déclenchement de la release.

- [X] T003 [US1] Ajouter les contrôles sans réseau des déclencheurs, de la matrice et des quatre chemins de publication dans `tests/release_contract.rs`. Inclure `.github/workflows/release.yml` dans les sources de test de `package.nix`.
- [X] T004 [US1] Construire le tableau de bord et les deux cibles statiques à partir du tag dans `.github/workflows/release.yml`. Sur chaque runner natif, vérifier l’ELF, la somme et l’aide après extraction avant le transfert.
- [X] T005 [US1] Attendre les deux compilations, rassembler les paires et créer la release du tag avec les quatre fichiers dans `.github/workflows/release.yml`.

## Phase 4 — US2, installer le binaire (P2)

Test indépendant : identifier l’archive depuis le résultat de `uname -m`, puis vérifier et installer le binaire de la version choisie.

- [X] T006 [P] [US2] Documenter les deux noms d’archive dans `README.md`, les fichiers de somme et la commande d’installation commune.

## Phase 5 — Validation commune

- [X] T007 Exécuter les contrôles locaux listés dans `specs/GH-98-release-linux-arm64/quickstart.md` et relire le diff selon les critères d’acceptation.

## Dépendances et livraison

T001 et T002 précèdent l’implémentation. T003 précède T004 et T005, qui partagent le workflow. T006 peut avancer indépendamment du workflow, sur la base du contrat de fichiers. T007 vérifie les deux parcours. Le lot US1 fournit la publication et US2 en documente l’installation.
