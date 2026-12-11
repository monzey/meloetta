# Contrat HTTP v1 — Conformité Symphony §13.7.2 (GH-81)

Ce contrat complète le [contrat du tableau de bord](../../018-dashboard-activity-git-detail/contracts/dashboard.md) et le [contrat de relance opérateur](../../GH-69-dashboard-ticket-retry/contracts/retry-api.md) sans rompre aucun champ v1 existant.

## 1. Nouvel endpoint `POST /api/v1/refresh`

| Méthode et route | Description |
| --- | --- |
| `POST /api/v1/refresh` | Met en file un cycle immédiat de rechargement du workflow, de réconciliation des tentatives actives et de sondage du tracker, avec coalescing des demandes rapprochées. |

Toutes les réponses incluent `Cache-Control: no-store` et `Content-Type: application/json`.

### Sécurité et isolation locale
- Le serveur écoute exclusivement sur `127.0.0.1`.
- Applique la même vérification `verify_same_origin` que `POST /api/v1/{issue_identifier}/retry` (`Host` local `127.0.0.1`/`localhost`, `Sec-Fetch-Site` dans `{same-origin, none}` si présent, `Origin` ou `Referer` `http` local correspondant à `Host` si présent ; `Origin: null` refusé).
- En cas de refus (`403 Forbidden`) :
  ```json
  {
    "error": {
      "code": "forbidden_origin",
      "message": "Cross-origin refresh requests are forbidden"
    }
  }
  ```

### Méthodes non autorisées
Toute méthode autre que `POST` (par exemple `GET /api/v1/refresh`) retourne `405 Method Not Allowed` avec `Allow: POST`, `Cache-Control: no-store` et :
```json
{
  "error": {
    "code": "method_not_allowed",
    "message": "Method not allowed"
  }
}
```
La route statique `/api/v1/refresh` prime sur `/api/v1/{issue_identifier}`.

### Corps de requête (optionnel)
- Corps vide (ou espaces blancs uniquement) ou `{}` (taille maximale 1 024 octets) : accepté.
- Tout JSON malformé, non-objet, contenant des champs inconnus ou dépassant 1 024 octets : `400 Bad Request` :
  ```json
  {
    "error": {
      "code": "invalid_request",
      "message": "Invalid refresh request body"
    }
  }
  ```

### Réponses

#### `202 Accepted` — Rafraîchissement planifié ou fusionné
```json
{
  "queued": true,
  "coalesced": false,
  "requested_at": "2026-12-11T20:00:00Z",
  "operations": ["poll", "reconcile"]
}
```
- `coalesced` vaut `false` pour la demande qui déclenche le cycle et `true` pour toute demande concurrente ou reçue tant que ce cycle est en attente ou en cours d’exécution.
- `requested_at` est horodaté en UTC au format RFC 3339.

#### `503 Service Unavailable` — Orchestrateur indisponible
```json
{
  "error": {
    "code": "orchestrator_unavailable",
    "message": "Orchestrator is unavailable"
  }
}
```

## 2. Enrichissement de `GET /api/v1/state` et `GET /api/v1/events`

### Champ racine `rate_limits`
- Présent à la racine de `GET /api/v1/state` et de chaque événement SSE `state` de `GET /api/v1/events`.
- Vaut `null` lorsqu’aucune limite de débit non secrète n’a encore été observée.
- Sinon, contient le dernier objet JSON de limites de débit observé par l’orchestrateur, assaini selon `SPEC.md` §15.3 (suppression récursive des clés sensibles, en-têtes HTTP et champs bruts `raw`, caviardage des motifs secrets dans les chaînes, conservation des métriques de quotas non sensibles).

### Champs `session_id` et `state` dans `running[]`
Chaque entrée de `running[]` ajoute :
- `session_id` (`string | null`) : identifiant de session courant de la tentative (`null` avant réception du démarrage de session).
- `state` (`string`) : état courant du ticket dans le tracker (par exemple `"open"` pour GitHub Issues).

Tous les champs historiques (`generated_at`, `counts`, `running`, `retrying`, `issues`, `agent_totals`, `metrics_by_agent`, `codex_totals`, `agent_kind`, `attempt`, `turn_count`, `started_at`, `seconds_running`, `tokens`, `phase`, etc.) sont intégralement conservés.

## 3. Enrichissement de `GET /api/v1/{issue_identifier}`

Lorsque `running` n’est pas `null`, l’objet `running` expose également :
- `session_id` (`string | null`)
- `state` (`string`)

Tous les champs existants (`issue_id`, `issue_identifier`, `issue_title`, `issue_url`, `last_event`, `last_result`, `review`, `current_activity`, `running`, `retry`, `retryable`, `activity`, `last_turn_summary`, `git`) restent inchangés.
