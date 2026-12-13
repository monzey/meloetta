# Validation GH-77

Exécuter les contrôles suivants dans devenv si disponible.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Les tests unitaires vérifient la sélection du SHA et la priorité des échecs, le nettoyage des séquences terminal et des secrets, les limites UTF-8 et le repli en cas de diagnostic indisponible.

La CI `nix.yml` exécute aussi `github_contract` avec ses sockets locaux. Les scénarios vérifient la requête signée sans authentification, le traitement des refus, de l’expiration et d’un dépassement de taille, ainsi que la conservation des retours de revue.
