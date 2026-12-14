# Validation de GH-106

Exécuter cette suite depuis la racine, dans `devenv shell` si disponible.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace \
  --test cli --test multi_workflow
```

Les doubles locaux couvrent le routage de deux projets par leurs labels sur un
tracker commun, les tickets homonymes de deux trackers, la correction d’un
routage ambigu, le plafond partagé et la relance après redémarrage. Vérifier les
tests frontend avec `npm --prefix dashboard test` et le paquet frontend avec
`npm --prefix dashboard run build` après installation des dépendances.

Pour un essai sur des dépôts configurés, utiliser le [contrat de lancement](contracts/instance.md)
avec deux copies racines disjointes et un plafond de un. Consulter les journaux
et les deux vues depuis l’index. Un ticket portant les deux labels attend
jusqu’au retrait d’un label. Interrompre ensuite l’instance pendant une tentative.
Relancer avec les mêmes fichiers et vérifier la reprise depuis la même copie.
