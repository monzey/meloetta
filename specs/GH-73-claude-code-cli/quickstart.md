# Validation GH-73

Depuis la racine du dépôt, avec Cargo fourni par devenv si disponible, exécuter :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test claude_contract --test codex_contract \
  --test grok_contract --test orchestration --test speckit --test workflow --test workspace
npm --prefix dashboard test
npm --prefix dashboard run build
```

La fausse CLI couvre l’activité, les compteurs, les erreurs d’accès, le quota, les délais et l’annulation sans appeler Claude. L’orchestrateur exécute la fausse CLI pour vérifier l’inactivité, la bascule dans les deux sens et la remise locale. Les tests de publication en mémoire vérifient les opérations GitHub et la condition de remise après la CI. Le job `test` de `nix.yml` vérifie le transport par `meloetta agent-tool` dans `github_contract`.
