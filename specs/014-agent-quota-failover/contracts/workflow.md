# Contrat — Préférences d’agents et quota

```yaml
agent:
  kind: codex
  fallback: [antigravity]
```

Les noms reconnus sont `codex` et `antigravity`. L’ordre est celui de la déclaration. L’omission de `kind` choisit Codex. L’omission de `fallback` équivaut à une liste vide. Une entrée inconnue ou dupliquée est refusée au chargement, et les paramètres de chaque agent choisi sont validés.

Le tableau de bord reprend la date `due_at` des relances. Une attente sur quota indique `agent_quota_wait` et le prochain `agent_kind` compatible. Après bascule, l’activité de la tentative indique l’agent précédent et le motif. Les outils de publication gardent leurs [contrats existants](../../013-antigravity-publication/contracts/command.md).
