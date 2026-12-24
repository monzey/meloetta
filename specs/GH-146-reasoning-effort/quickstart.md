# Validation
Depuis la racine dans devenv, exécuter avec les doubles locaux
```sh
cargo test --locked --lib --bins --test antigravity_contract --test build_version --test claude_contract --test cli --test ci_contract --test codex_contract --test grok_contract --test multi_workflow --test ntfy_contract --test orchestration --test release_contract --test speckit --test workflow --test workspace
```
Vérifier le succès des contrats avec et sans effort et la conservation du dernier workflow valide.
