# Validation GH-78

Exécuter les commandes depuis la racine du dépôt, dans `devenv shell` si l’environnement est disponible.

## Suite locale

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Tous les tests sélectionnés doivent réussir. La cible `github_contract` est exécutée par la CI dans `nix.yml`.

## Passages répétés en parallèle sous Linux

```sh
set -e
for iteration in $(seq 1 20); do
  cargo test --locked --test antigravity_contract --test grok_contract -- --test-threads=8
done
```

Les 20 passages doivent réussir. Les tests conservent le lancement de `fake agy` et `fake grok` ainsi que les assertions sur les résultats attendus, notamment le résultat tronqué d’Antigravity.
