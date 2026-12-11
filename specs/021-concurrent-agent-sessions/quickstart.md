# Validation — GH-9

Exécuter les commandes depuis la racine du dépôt avec la chaîne Rust de devenv.

```sh
devenv shell -- cargo test --locked --test workflow
devenv shell -- cargo test --locked --test orchestration
devenv shell -- cargo test --locked
```

- Les tests de configuration vérifient les plafonds, la normalisation, les entrées ignorées
  et la valeur de repli.
- Les tests d’orchestration observent des sessions simultanées, le blocage puis la libération
  d’une place aux deux plafonds et le décompte après un changement d’état.
- Les mêmes tests vérifient le retrait ciblé, la relance dans la même copie, l’attente de
  toutes les fins à l’arrêt et les vues du tableau de bord.
