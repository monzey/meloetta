# Contrat — Sélection du modèle Codex

## Entrée dans WORKFLOW.md

```yaml
codex:
  model: gpt-5.4
```

Le champ est optionnel et suit [la validation du modèle de données](../data-model.md). Le modèle configuré localement est utilisé quand le réglage est absent ou `null`.

## Échange avec Codex app-server

| Configuration effective | `thread/start.params` | `turn/start.params` |
| --- | --- | --- |
| Chaîne valide | Contient `model` avec la chaîne configurée | Hérite du modèle du fil, champ `model` absent |
| Champ omis ou `null` | Champ `model` absent | Champ `model` absent |

Le contrat s’applique à chaque nouveau fil. Le rechargement suit [SPEC.md](../../../SPEC.md) §6.2–6.3.
