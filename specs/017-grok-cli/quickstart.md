# Guide de validation — Adaptateur Grok CLI

## Prérequis

- Toolchain Rust et Node.js (fournis par `devenv` / Nix).
- Pour une validation réelle hors tests simulés : CLI `grok` installée dans le `PATH` et authentifiée via `grok login` (ou `XAI_API_KEY`).

## Validation automatisée

1. **Tests Rust complets** (contrat Grok, workflow, orchestration, publication/revue) :

```sh
cargo test --locked
```

2. **Tests unitaires et build du tableau de bord Solid** :

```sh
npm --prefix dashboard test
npm --prefix dashboard run build
```

3. **Construction et vérification du paquet Nix** :

```sh
nix build
./result/bin/meloetta --help
```

## Validation manuelle avec une installation Grok authentifiée

1. Configurer `WORKFLOW.md` avec `agent.kind: grok` (ou `agent.fallback: [antigravity, grok]`) et une section `grok:` adaptée (ex. `permission_mode: bypassPermissions` ou règles `--allow` dans la configuration locale de Grok).
2. Lancer `meloetta --port 8080` et vérifier sur `http://127.0.0.1:8080` :
   - affichage de l’agent `Grok` dans les tentatives actives, les relances, les bascules sur quota et la section `Métriques par agent` ;
   - émission de `session_metrics` avec `"agent_kind":"grok"` dans les journaux JSON ;
   - création de `.git/meloetta-local-handoff` sans `github_publish`, ou publication/revue via `meloetta agent-tool` avec `github_publish` actif.
