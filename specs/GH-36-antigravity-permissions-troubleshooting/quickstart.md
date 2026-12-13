# Validation — GH-36

## 1. Valider le JSON et la règle `command(regex:...)` de `README.md`

Depuis la racine du dépôt, vérifier que :

1. Le bloc JSON d’exemple `~/.gemini/antigravity-cli/settings.json` dans `README.md` est un JSON strictement valide.
2. Les jetons regex de la règle `meloetta agent-tool` (chaque jeton ancré `^(?:pattern)$`) :
   - **matchent** les commandes réellement émises par `src/adapters/publication.rs` :
     - `'/nix/store/0123456789abcdef0123456789abcdef-meloetta-0.0.1/bin/.meloetta-wrapped' agent-tool '/tmp/mlt-phrgjR/rpc' github_publish '{"commit":"abc"}'`
     - `'/nix/store/0123456789abcdef0123456789abcdef-meloetta-0.0.1/bin/meloetta' agent-tool '/tmp/mlt-aB3dE9/rpc' github_review_feedback '{}'`
     - `'/nix/store/0123456789abcdef0123456789abcdef-meloetta-0.0.1/bin/.meloetta-wrapped' agent-tool '/tmp/mlt-Zz0912/rpc' github_handoff '{"commit":"abc"}'`
   - **rejettent** les opérations hors périmètre (§10.5 et §15.5) :
     - autre sous-commande `meloetta` (ex. `'/nix/store/.../bin/.meloetta-wrapped' --workflow WORKFLOW.md`),
     - autre socket (ex. `'/tmp/autre/rpc'`, `'/run/docker.sock'`),
     - outil inconnu (ex. `github_delete_repo`),
     - binaire hors chemin de déploiement (ex. `'./meloetta'`, `'/tmp/meloetta'`).

## 2. Vérifier la cohérence documentaire et les ancres

1. Comparer chaque libellé et événement cité dans `### Dépannage des statuts courants` avec `dashboard/src/labels.js`, `src/orchestrator.rs`, `src/adapters/antigravity.rs` et `src/adapters/github/publish/blocked.rs`.
2. Vérifier que les ancres internes ajoutées dans `README.md` (notamment `#permissions-headless-antigravity`) correspondent exactement aux titres GitHub Markdown.
3. Vérifier `git diff --check`.

## 3. Exécuter les tests Cargo locaux prescrits

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

La suite complète (y compris `github_contract`) s’exécute dans le job `test` de `.github/workflows/nix.yml`.
