# Recette — Métriques de tous les agents

Depuis la racine du dépôt, avec devenv et les dépendances du tableau de bord disponibles :

```sh
devenv shell -- npm --prefix dashboard ci
devenv shell -- npm --prefix dashboard test
devenv shell -- npm --prefix dashboard run build
devenv shell -- cargo test --locked
```

Le faux Antigravity couvre un résultat sans usage et un flux contenant plusieurs étapes avec un cumul final partiel. Les tests d’orchestration observent Codex suivi d’Antigravity, la durée de chaque agent pendant la tentative et après sa fin, le journal de fin et les deux représentations HTTP. Le rendu affiche les totaux globaux, chaque agent et les mesures de la tentative active.

Pour une recette de service, activer le tableau de bord avec `--port 0` et ouvrir l’adresse journalisée. Après une tentative Codex suivie d’une tentative Antigravity, vérifier les deux lignes, le cumul global et le compteur de durée actif. Consulter le [contrat](contracts/metrics.md) pour les champs JSON.
