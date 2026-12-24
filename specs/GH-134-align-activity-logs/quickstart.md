# Quickstart: vérifier les journaux d’activité

## Prérequis

Environnement devenv du dépôt (toolchain Rust). Aucun service externe. Ne pas lancer `github_contract` ni `ntfy_http_contract`.

## Contrôles

Depuis la racine du dépôt :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Contrôle ciblé pendant l’implémentation :

```sh
cargo test --locked --lib dashboard:: \
  --test grok_contract --test claude_contract \
  --test antigravity_contract --test codex_contract
```

## Résultats attendus

- Grok, scénario `thinking_stream` : une réflexion close par pensée, texte accumulé, aucune ligne « Réflexion » vide, deux messages d’assistant, compte rendu égal au dernier message et non au résultat recollé.
- Grok, scénario `transitions` : une commande, un fichier et un outil en échec dans la chronologie repliée ; le résultat sans message d’assistant reste le compte rendu.
- Claude, scénario `transitions` : une commande, un fichier et un outil, message d’assistant terminé, réflexion en cours, résultat identique sans seconde ligne.
- Antigravity, scénario `transitions` : mêmes regroupements, et pas de second message lorsque le résultat répète la réponse close.
- Codex, flux `activity` : les paires au libellé identique se replient en une ligne ; les paires au libellé différent restent deux lignes.
- `activity_ring_buffer_is_bounded_deduplicated_and_exposed_with_title_and_summary` reste vert : 50 étapes, déduplication stricte, compte rendu borné.
