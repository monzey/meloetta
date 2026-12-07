# Vérification GH-4

Depuis la racine du dépôt, lancer la suite complète avec `devenv shell cargo test --locked`. Les tests du contrat GitHub démarrent un serveur HTTP sur un port local.

Pour vérifier GH-4 dans un environnement sans accès aux sockets réseau, utiliser la chaîne Rust et les dépendances Cargo disponibles localement.

```sh
cargo test --locked --offline --test workflow --test codex_contract --test orchestration
```

Les tests de configuration couvrent les valeurs admissibles et le défaut. Le faux tracker et le faux app-server vérifient les plafonds de un, deux et trois tours, le retrait, l’échec d’un tour et l’échec de relecture. Pour chaque plafond, ils vérifient un seul processus, un seul thread et une relecture après chaque tour réussi.
