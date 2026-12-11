# Validation — GH-62

Dans le checkout du ticket, utiliser devenv si accessible pour exécuter les contrôles ci-dessous.

```sh
cargo clippy --locked --lib --bins
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
git diff --check
```

Le double d’orchestration simule deux PR remises qui ciblent la même base. La première disparaît après fusion. La seconde passe par le calcul puis le conflit confirmé, la réactivation, la reprise dans la copie existante et la CI de la correction. Les cas de panne et de périmètre exercent les protections. La suite complète, avec `github_contract`, se déroule en CI.
