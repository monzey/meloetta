# Validation — GH-34

Dans la copie du ticket, utiliser devenv si accessible pour lancer les
contrôles. Les scénarios CLI reposent sur des fichiers temporaires et se
terminent pendant l’analyse des arguments ou du workflow. Ils couvrent les
formes documentées dans le [contrat CLI](contracts/cli.md).

```sh
rustfmt --edition 2024 --check src/main.rs src/workflow.rs tests/cli.rs
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace --test cli
git diff --check
```

Depuis la racine d’un clone déjà configuré, les commandes suivantes chargent
respectivement le workflow par défaut, un chemin positionnel et le même chemin
via l’option historique.

```sh
meloetta
meloetta config/WORKFLOW.md --port 8080
meloetta --port 8080 --workflow config/WORKFLOW.md
```
