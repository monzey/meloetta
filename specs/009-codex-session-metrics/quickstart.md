# Validation — GH-11

Depuis la racine du dépôt, disposer de devenv et des dépendances verrouillées dans Cargo.lock.

```sh
devenv shell -- cargo test --locked --test codex_contract
devenv shell -- cargo test --locked --test orchestration session_metrics
devenv shell -- cargo test --locked
```

- Le faux app-server envoie des formes cumulatives actuelles et historiques, des compteurs partiels et des événements sans total exploitable. Le test vérifie les valeurs transmises au cœur.
- L’agent simulé couvre les doublons, les baisses, le changement de tour, une nouvelle tentative et une mise à jour tardive. L’horloge contrôlée vérifie les durées des tentatives terminées et annulées ainsi que leur affichage en cours de tentative. Les journaux vérifient le remplacement et la conservation des limites.
- En exécution normale, chercher `session_metrics` et `attempt_finished` dans les journaux du processus. Le [contrat des journaux](contracts/session-metrics.md) précise les champs et leur unité.
