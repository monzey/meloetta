# Recette — Réglages Antigravity

Depuis la racine du dépôt, exécuter dans devenv si l’environnement est accessible.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

- Les tests `workflow` vérifient les modes admis, les valeurs rejetées et les champs omis.
- Les tests `antigravity_contract` vérifient les arguments réellement reçus par le faux `agy`, la mise à jour des réglages et la suspension lors d’un rechargement invalide.
- La suite complète est exécutée par `nix.yml` en CI.
