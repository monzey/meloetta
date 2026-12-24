# Validation locale

Depuis la racine dans le profil devenv, avec les dépendances npm du tableau de bord installées, exécuter la sélection sans socket.

```sh
npm --prefix dashboard run build
cargo test --locked --lib --bins \
  --test antigravity_contract \
  --test build_version \
  --test claude_contract \
  --test cli \
  --test ci_contract \
  --test codex_contract \
  --test grok_contract \
  --test multi_workflow \
  --test ntfy_contract \
  --test orchestration \
  --test release_contract \
  --test speckit \
  --test workflow \
  --test workspace
```

Dans `multi_workflow`, les tests créent leurs dépôts temporaires. Vérifier que
`remote_workflow_updates_future_runs_and_preserves_active_copy` applique les nouvelles
consignes et conserve l’édition locale, puis que
`refused_root_change_keeps_both_workflows_dispatching` lance les deux tickets dans
leurs racines initiales. Aucun accès GitHub réel n’est nécessaire.
