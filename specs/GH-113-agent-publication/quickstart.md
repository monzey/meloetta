Dans devenv, lancer cargo test --locked --lib puis vérifier les scénarios de publication et de refus. Tester une déclaration avec la section de liaison et relancer feedback après redémarrage.

Pour les scénarios ciblés, exécuter dans le profil devenv la sélection locale du ticket.

```sh
cargo test --locked --lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace
```

Vérifier en particulier agent_branch_survives_restart_and_can_be_registered_without_writes, workspace_start_and_available_targets_are_independent et migrate_existing_pull_then_reject_unrelated_branch_and_corrupt_state. La suite HTTP est réservée à GitHub Actions.
