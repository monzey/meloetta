# Validation — Tableau de bord

Depuis la racine du dépôt, dans devenv, compiler et vérifier la page puis exécuter les tests.

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked
```

Avec un workflow et les credentials Meloetta déjà configurés, utiliser `cargo run --locked -- --port 0` et ouvrir l’adresse `dashboard_listening` journalisée. Pour arrêter le processus, utiliser Ctrl+C.

Vérifier que l’issue active, les échéances de relance et les résultats affichent leurs derniers événements. Une PR et son statut CI apparaissent à mesure des observations. Interrompre le flux puis vérifier que la page récupère l’état courant à la reconnexion. Sans `--port` et sans `server.port`, le journal ne contient aucune adresse d’écoute.
