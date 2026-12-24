# Vérifier la file

Dans le profil devenv, depuis la racine du dépôt, préparer et tester le tableau
de bord avant les tests Rust qui intègrent les fichiers compilés.

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Dans les tests d’orchestration, vérifier que la clôture retire la revue au
poll et à la reprise sans modifier les cumuls, et que les erreurs conservent
la ligne. Les tests de la file vérifient que l’activité prime sur l’historique.
