# Quickstart: revue automatique du workflow

Prérequis : profil devenv si disponible, sinon la toolchain Cargo du dépôt. Ne pas lancer `github_contract`, `ntfy_http_contract`, `cargo test --locked` sans cibles, ni `nix build` avec les tests du paquet.

1. Charger `WORKFLOW.md`. La revue conserve `In Review` et `nix.yml`. `automatic.agent` vaut `codex`, `automatic.max_rounds` vaut 3, et les consignes citent `spec.md`, `plan.md`, `tasks.md`, `AGENTS.md`, `SPEC.md`, la constitution, les secrets, les tests, `docs/` et `README.md`, ainsi que le fichier, le risque et un exemple.
2. Rendre le prompt d’un ticket décrit. Il contient `automatic_review_pending` dans « Passage en revue » et la prise en compte des corrections automatiques dans « Retours de revue ».
3. Commande :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Le critère ciblé de ce ticket est `--test workflow`. La suite complète, y compris les sockets, reste le job `test` de `nix.yml`.
