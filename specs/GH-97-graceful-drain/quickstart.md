# Vérifier l’arrêt progressif

Exécuter depuis la racine du dépôt, dans devenv si disponible.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace \
  --test claude_contract --test cli
```

- À vide, vérifier que l’orchestrateur termine sans attendre le prochain tick.
  La suite CI vérifie aussi la sortie au code 0 du processus réel via
  `SIGUSR1` et la livraison de la réponse HTTP `202` à vide.
- Avec des tentatives actives et une relance échue, vérifier que le service
  attend la fin des tentatives, refuse le tour suivant et conserve la reprise.
- Pendant le drain, vérifier la réconciliation d’un ticket retiré, le délai
  d’inactivité et la priorité de l’arrêt immédiat.
- Vérifier les codes et le corps de la réponse HTTP en mémoire, ainsi que l’état
  dans les réponses et le flux SSE. Voir [le contrat](contracts/drain.md).
