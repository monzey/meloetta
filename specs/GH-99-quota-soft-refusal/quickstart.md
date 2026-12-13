# Validation GH-99

Dans devenv si disponible, depuis la racine du dépôt :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Attendu :

- Un tour dont le diagnostic annonce « Individual quota reached. Resets in … » et dont un outil sort en `PERMISSION_DENIED` ou en soft-refus produit un quota avec l’échéance.
- Le même refus sans quota produit `antigravity_permission_denied`.
- Une authentification et une erreur d’outil ordinaire conservent leur issue.
- Un quota ainsi classé bascule vers l’agent suivant dans la même copie. Un refus sans quota ne bascule pas.
- Le journal et le tableau de bord indiquent `agent_quota_exhausted` pour le tour mixte.

Le workflow `.github/workflows/nix.yml` exécute `github_contract` dans le job `test` et la construction Nix dans les jobs `build`.
