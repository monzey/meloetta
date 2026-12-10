# Tâches — Publication GitHub depuis Antigravity

## Préparation

- [X] T001 Vérifier la base GH-26, le chemin du ticket et la disponibilité des outils indiqués dans specs/013-antigravity-publication/quickstart.md.

## Fondations

- [X] T002 Relire la validation, les accès et les transitions du publisher dans src/adapters/github/publish.rs et src/adapters/codex.rs.

## US1 — Publier un commit validé

**Test indépendant** — Le faux agent obtient un lien du service pour le commit et une PR brouillon.

- [X] T003 [US1] Ajouter les cas de configuration dans tests/workflow.rs et de lancement du faux agent dans tests/github_contract.rs.
- [X] T004 [US1] Activer le publisher commun dans src/main.rs et src/workflow.rs.
- [X] T005 [US1] Relier une commande locale à un canal de tentative dans src/adapters/antigravity.rs et src/adapters/antigravity/publication.rs. Appliquer le modèle « La requête contient uniquement le nom de l’outil et son objet d’arguments. »

## US2 — Reprendre une publication et sa revue

**Test indépendant** — Le même commit publié depuis Codex retourne la même PR dans Antigravity. La CI reste exigée.

- [X] T006 [US2] Tester le rejeu après Codex, la lecture de revue et l’attente de CI via le double dans src/adapters/github/publish/tests.rs.
- [X] T007 [US2] Partager l’état et le dispatch des appels en préservant les transitions Codex dans src/adapters/github/publish/session.rs et src/adapters/codex.rs.

## US3 — Diagnostiquer les erreurs et isoler les accès

**Test indépendant** — Le faux agent ne reçoit aucun jeton et obtient des diagnostics sans perdre le commit.

- [X] T008 [US3] Couvrir les échecs et le rejeu dans src/adapters/github/publish/tests.rs et l’environnement du processus dans tests/github_contract.rs.
- [X] T009 [US3] Appliquer l’environnement filtré, l’arrêt avec la tentative, les requêtes bornées et les diagnostics dans src/adapters/antigravity.rs et src/adapters/antigravity/publication.rs.

## Validation

- [X] T010 Documenter la commande et la configuration dans README.md et vérifier la cohérence avec specs/013-antigravity-publication/contracts/command.md.
- [X] T011 Contrôler le diff, le format et les tests Cargo, puis consigner les vérifications dans specs/013-antigravity-publication/quickstart.md.

## Dépendances et livraison

T001 et T002 précèdent l’implémentation. US1 donne le parcours nominal. US2 s’appuie sur ce transport et US3 en couvre les refus. Les tests de configuration et les fixtures de transport peuvent être préparés indépendamment. Les tâches qui modifient le même fichier restent séquentielles. L’ensemble des trois scénarios forme la livraison.
