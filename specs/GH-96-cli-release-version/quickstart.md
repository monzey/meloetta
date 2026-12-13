# Vérifier la version de Meloetta

Depuis la racine du dépôt, utiliser le shell devenv lorsqu’il est disponible.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace \
  --test cli --test build_version

env -u MELOETTA_VERSION cargo run --locked -- --version
MELOETTA_VERSION=v0.4.0 cargo run --locked -- -V
MELOETTA_VERSION= cargo run --locked -- --version
```

Les trois appels de version affichent respectivement la version du paquet, `meloetta 0.4.0`
et à nouveau la version du paquet. Le test CLI lance directement le binaire sans configuration.

À la publication d’un tag `vX.Y.Z`, vérifier dans le job de release que l’étape
`Verify and package` réussit avec le binaire extrait de l’archive, selon le
[contrat](contracts/version.md).
