# Vérification — GH-72

Dans devenv si disponible, exécuter les contrôles sans socket.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Les doubles locaux permettent de vérifier les cumuls par agent sur deux
démarrages et de comparer la réponse HTTP en mémoire à l’historique enregistré.
Vérifier également la limite de 50 résultats, les fichiers hors périmètre et
illisibles, les écritures atomiques et la reprise de quotas et de relances.
La suite complète est exécutée par le workflow `nix.yml`.
