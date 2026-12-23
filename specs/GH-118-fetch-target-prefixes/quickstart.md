Dans devenv, exécuter :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Les tests de publication couvrent une cible `feat-dashboard` créée après la copie, le refus avant push, la reprise de la même PR et un conflit qui rafraîchit `refs/remotes/meloetta/feat-dashboard` sans effacer le travail local. Ne pas lancer `github_contract` ni `nix build` avec les tests du paquet.
