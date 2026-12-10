# Vérifier le suivi de CI

Dans `devenv shell`, lance les contrôles du tableau de bord et la suite Rust.

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo fmt --all -- --check
cargo test --locked
```

Les doubles d’intégration couvrent un run en attente avec un autre ticket en cours, un succès suivi d’un retrait du label, un échec qui transmet le SHA et le lien, un SHA remplacé et des erreurs temporaires. Vérifie que le résultat observé est disponible via l’API du tableau de bord entre les tentatives.

Dans un projet de test avec `github_publish.review` configuré, publie un SHA sur sa PR brouillon, puis laisse l’agent terminer. Observe la ligne de suivi dans le tableau de bord et vérifie que le lien ouvre le run correspondant. Une fois la CI réussie, la PR doit être prête pour revue et l’issue ouverte doit avoir perdu le label de routage.
