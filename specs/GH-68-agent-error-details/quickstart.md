# Validation GH-68

Dans devenv si disponible, exécuter :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace \
  --test claude_contract
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
```

Vérifier le refus explicite et les extraits sans secret factice, notamment au seuil de 500 caractères. Les tests HTTP avec sockets passent dans `nix.yml`.
