# Vérifier GH-104

Exécuter la suite suivante dans devenv, si disponible.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

- **US1** — Avec le workflow du [contrat](contracts/publication.md), créer une copie dont la base a avancé sur Rotom. Vérifier la révision initiale, publier, puis republier. Contrôler que la PR reste la même et pointe vers l’issue Arceus. Vérifier le signalement de blocage sur Arceus.
- **US2** — Redémarrer pendant l’attente de CI, puis après la remise. Confirmer le suivi du SHA, la remise et la reprise de conflit de la PR Rotom, et les transitions de labels sur Arceus. Simuler un changement de destination pendant la reprise.
- **US3** — Utiliser un même numéro avec deux trackers et une destination commune. Vérifier les branches distinctes et le refus d’une association étrangère. Refaire la publication sans préciser de destination pour vérifier le parcours historique.

Le job `test` de `.github/workflows/nix.yml` exécute la suite complète, avec la cible HTTP `github_contract`.
