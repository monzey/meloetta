# Validation locale GH-54

Depuis la racine du dépôt, dans `devenv shell` lorsqu’il est disponible, exécuter :

```sh
cargo test --locked workspace_base
cargo test --locked
```

Les tests construisent les dépôts source et distant localement. Les cas de création comparent les SHA et les fichiers vus par les hooks à la base distante. Les cas de reprise conservent les commits et les fichiers locaux. Le scénario de panne pilote le temps Tokio pour vérifier le motif, le délai de relance et l’absence de lancement avant la récupération. Les contrôles d’isolation utilisent exclusivement un jeton factice.

Si la cible `github_contract` échoue car le bac à sable interdit l’écoute TCP locale, lancer la suite avec cette seule cible écartée et consigner le report sur la PR brouillon.
