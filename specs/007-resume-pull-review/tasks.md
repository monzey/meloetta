# Tâches — Reprendre une revue de PR (GH-15)

## Préparation

- [X] T001 Vérifier la cible Spec Kit, les conventions et les ignores dans .specify/feature.json et .gitignore.

## Fondations

- [X] T002 Tester la configuration revue, sa compatibilité et le label requis dans tests/workflow.rs.

## US1 — Remettre une PR après validation

**Validation indépendante** — La CI et le retrait libèrent le créneau. Un échec est rejouable sur le même SHA.

- [X] T003 [US1] Ajouter les cas CI exacte, retrait en échec, retrait confirmé et rejeu dans src/adapters/github/publish/tests.rs.
- [X] T004 [US1] Exposer la configuration facultative dans src/workflow.rs et la transmettre côté hôte dans src/main.rs. Exiger un label non vide parmi les labels requis et un fichier de workflow CI configuré.
- [X] T005 [US1] Ajouter github_handoff dans src/adapters/github/publish/review.rs. Exiger un numéro positif et l’identité GitHub du ticket, une issue ouverte, le SHA complet du HEAD local et publié, et la CI de cette PR pour ce SHA.
- [X] T006 [US1] Encadrer la remise dans src/adapters/codex.rs, src/agent.rs et src/orchestrator.rs. Garder la copie, libérer le créneau et exclure le blocage en mémoire.

## US2 — Relire les retours et reprendre

**Validation indépendante** — Après redémarrage, la remise du label autorise la lecture des retours et la republication sur la même PR.

- [X] T007 [US2] Tester la portée de lecture, la réconciliation concurrente et la reprise avec les faux GitHub et app-server dans src/adapters/github/publish/tests.rs.
- [X] T008 [US2] Ajouter la lecture paginée dans src/adapters/github/publish/review.rs et l’exposer dans src/adapters/codex.rs. Renvoyer le lien et le corps des commentaires, l’état et le SHA des revues, le chemin, le côté et les lignes actuelles ou originales des fils non résolus.
- [X] T009 [US2] Protéger la révision dans src/adapters/github/publish.rs. Exiger un numéro de PR positif, la tête déterminée par le ticket, le même dépôt de tête et de base, la base configurée et une PR ouverte.

## Intégration et validation

- [X] T010 Décrire et activer le cycle et les permissions dans WORKFLOW.md et README.md.
- [X] T011 Vérifier les scénarios, les tests Cargo et le diff selon quickstart.md et les critères de spec.md.

## Dépendances

T001 précède les autres tâches. Les tests de chaque scénario précèdent le code correspondant. Les deux histoires partagent l’adaptateur et sont mises en œuvre dans l’ordre. La première histoire constitue le lot initial de remise. Les vérifications de configuration et la préparation des scénarios adaptateur peuvent être faites indépendamment avant l’implémentation.

## Vérification de GH-15

- `cargo fmt --all -- --check` et `git diff --check` réussissent.
- `cargo test --locked --offline --lib --bins --test codex_contract --test orchestration --test workflow --test workspace` réussit avec 50 tests. `cargo test --locked --offline --doc` réussit sans doctest.
- `cargo test --locked --offline` atteint les trois tests de `github_contract`. Ils échouent à l’ouverture du socket TCP local dans `tests/github_contract.rs:10` avec `Operation not permitted`. Cette cible est reportée à la CI.
- `devenv shell cargo test --locked` reste bloqué par l’accès au cache Nix et au téléchargement de nixpkgs dans le bac à sable. Les contrôles Cargo ont été exécutés avec la chaîne locale Rust 1.99.1.
