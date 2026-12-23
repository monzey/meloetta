# Validation — Pulse Terminal

Prérequis : devenv (Rust et Node 22). Ne pas lancer `github_contract`, `cargo test --locked` sans cibles, ni `nix build`.

```sh
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Résultats attendus :

- les tests Node couvrent le compte à rebours `T-MM:SS`, les filtres, le chargement du catalogue et les POST de rafraîchissement et de drain ;
- `npm run build` produit `dashboard/dist/` ;
- le test de routeur vérifie `GET /api/v1/workflows` (rangs, préfixes, compteurs, absence de secret) et le HTML servi sur `/` et `/workflows/1/` ;
- les contrats HTTP existants du tableau de bord restent verts.

La suite GitHub Actions complète reste le job `test` de `nix.yml`.
