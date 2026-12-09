# Recette GH-10

Depuis la racine du dépôt, disposer de Git, de devenv et du cache des dépendances Rust, ou
d’un accès permettant le téléchargement des dépendances verrouillées.

```sh
devenv shell -- cargo test --locked --test workspace --test workflow
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo test --locked
git diff --check
```

Les tests démarrent le binaire avec un dépôt Git local temporaire et un jeton factice. Ils
vérifient où la racine est créée pour les différentes formes de sélection et de configuration.
Les essais de refus vérifient le code de sortie et le motif. La recette ne nécessite ni ticket
réel, ni agent réel, ni accès au service de suivi.

La suite complète requiert la permission d’ouvrir un socket sur `127.0.0.1` pour le serveur
de test du contrat GitHub. Si le bac à sable refuse ce socket, exécuter toutes les autres cibles
et vérifier les trois tests de `github_contract` dans la CI de la PR brouillon.

```sh
cargo test --offline --locked --lib --bins --test codex_contract --test orchestration --test workflow --test workspace
cargo test --offline --locked --doc
```

Les emplacements et échecs attendus figurent dans le [contrat de lancement](contracts/configuration.md).
