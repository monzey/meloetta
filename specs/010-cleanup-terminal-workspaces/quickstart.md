# Validation — GH-7

Exécuter les commandes depuis la racine du dépôt dans l’environnement devenv, avec Git et le cache Cargo disponibles.

- `devenv shell -- cargo test --locked --test orchestration startup` vérifie la suppression des copies terminales autorisées, la conservation des autres copies et le sondage après une lecture terminale en échec.
- `devenv shell -- cargo test --locked --test github_contract` exerce le [contrat GitHub](contracts/github-state-list.md) avec un serveur HTTP local. La liste terminale doit suivre la pagination, exclure les pull requests et renvoyer une erreur si une page échoue.
- `devenv shell -- cargo fmt --check` et `devenv shell -- cargo test --locked` vérifient l’ensemble du projet. Si le bac à sable interdit l’écoute TCP locale, exécuter toutes les autres cibles et reporter la cible `github_contract` à la CI.
