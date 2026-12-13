# Modèle des éléments documentés (GH-36)

## 1. Profil `~/.gemini/antigravity-cli/settings.json`

| Champ | Rôle | Valeurs documentées |
| --- | --- | --- |
| `agentMode` | Mode d’exécution local par défaut (surchargé par `antigravity.mode` / `--mode`) | `""` (`default`), `"accept-edits"`, `"auto"` |
| `toolPermission` | Politique de base des outils shell hors `auto` (ou surcharge `strict` / `always-proceed`) | `"request-review"`, `"proceed-in-sandbox"`, `"strict"`, `"always-proceed"` |
| `permissions.allow` | Règles explicites auto-approuvées (`action(target)`) | `command(regex:...)` pour `meloetta agent-tool` et `command(...)` ciblées (`git`, `cargo`, etc.) |
| `permissions.ask` | Règles forçant une approbation (prime sur `allow`) | Exemples d’interaction avec `deny > ask > allow` |
| `permissions.deny` | Règles bloquant immédiatement une action (prime sur `ask` et `allow`) | Exemples d’interaction avec `deny > ask > allow` |

## 2. Structure de la commande du pont de publication

```text
'<chemin_meloetta>' agent-tool '<socket>' <outil> '<objet JSON>'
```

- **Jeton 1** : chemin absolu quoté de l’exécutable courant (ex. `/nix/store/<hash32>-meloetta-<ver>/bin/.meloetta-wrapped` sous Nix, ou `/home/<utilisateur>/.local/bin/meloetta`).
- **Jeton 2** : sous-commande littérale `agent-tool`.
- **Jeton 3** : chemin absolu quoté du socket Unix temporaire de la tentative (`'/tmp/mlt-<suffixe>/rpc'` ou sous `TMPDIR`).
- **Jeton 4** : opération autorisée parmi `github_publish`, `github_review_feedback` et `github_handoff`.
- **Jeton 5** : objet JSON d’arguments transmis en argument shell quoté.

## 3. Statuts de dépannage du tableau de bord

| Code de statut | Libellé tableau de bord | Journal / diagnostic | Mécanisme de reprise |
| --- | --- | --- | --- |
| `antigravity_permission_denied` | Action refusée par Antigravity | Diagnostic `stderr` (`agy`), règles `settings.json`, mode/`toolPermission` | Corriger la politique, retirer `github_publish.blocked.label` si posé, puis **Détails** > **Relancer** ou `POST /api/v1/{issue_identifier}/retry` |
| `agent_quota_wait` | En attente de la disponibilité d’un agent | Logs `event = "agent_suspended"` (`agent_kind`, `due_at`) | Vérifier `agent.kind` / `agent.fallback` ou attendre l’échéance |
| `issue_refresh_failed` | Lecture du ticket impossible | Logs `event = "refresh_failed"` (champ `reason`) | Vérifier réseau, `MELOETTA_GITHUB_TOKEN` ou rate limit GitHub (reprise automatique ou `POST /api/v1/refresh`) |
| `max_failures_reached` | Plafond d’échecs consécutifs atteint | Logs / **Détails** / lien CI / commentaire de blocage | Corriger la cause, retirer `github_publish.blocked.label` si posé, puis **Détails** > **Relancer** ou `POST /api/v1/{issue_identifier}/retry` |
