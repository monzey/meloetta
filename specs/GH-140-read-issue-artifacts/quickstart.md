# Validation

Dans le profil devenv, construire les ressources locales puis lancer la sélection sans socket.

```sh
npm --prefix dashboard ci
npm --prefix dashboard run build
cargo test --locked --lib --bins --test antigravity_contract --test build_version --test claude_contract --test cli --test ci_contract --test codex_contract --test grok_contract --test multi_workflow --test ntfy_contract --test orchestration --test release_contract --test speckit --test workflow --test workspace
```

Vérifier que les tests de pièces jointes conservent le HTML intact,
rejettent les corps invalides et partagent les plafonds et les index.
Dans nix.yml, le contrat HTTP doit restituer les trois documents pour les deux
adaptateurs et conserver les entrées précédentes en cas de panne.
Voir [le contrat](contracts/github.md) et [le modèle](data-model.md).
