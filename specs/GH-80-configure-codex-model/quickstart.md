# Vérification — Modèle Codex

Depuis la racine du dépôt, ouvrir `devenv shell` si disponible puis lancer la sélection Cargo du ticket.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

La cible HTTP `github_contract` est exécutée par `nix.yml`.

- `workflow` vérifie le champ omis, `null`, une valeur valide et le rejet des valeurs invalides.
- `codex_contract` vérifie le [contrat JSON-RPC](contracts/codex-model.md) sur le faux app-server. Il observe aussi une modification du modèle seul, la suspension des départs après un modèle invalide et le retour au défaut après correction.
