# Contrat HTTP et UI — Relance ciblée d’un ticket (GH-69)

Ce contrat étend le [contrat du tableau de bord](../../018-dashboard-activity-git-detail/contracts/dashboard.md) sans rompre aucun champ v1 existant.

## 1. Nouvel endpoint HTTP local

| Méthode et route | Description |
| --- | --- |
| `POST /api/v1/{issue_identifier}/retry` | Réarme un ticket bloqué, en relance planifiée ou en remise locale et planifie sa vérification/relance immédiate au prochain cycle. |

Toute autre méthode HTTP (ex. `GET`) sur `/api/v1/{issue_identifier}/retry` renvoie `405 Method Not Allowed`.
Toutes les réponses incluent `Cache-Control: no-store` et `Content-Type: application/json`.

### Sécurité et isolation locale

Le serveur écoute exclusivement sur `127.0.0.1`. L’endpoint rejette avec `403 Forbidden` toute requête qui enfreint l’une des règles suivantes :

- `Host` présent dont l’hôte n’est pas `127.0.0.1` ni `localhost`.
- `Sec-Fetch-Site` présent dont la valeur n’est ni `same-origin` ni `none`.
- `Origin` présent dont le schéma n’est pas `http`, ou qui comporte userinfo/chemin/query/fragment, ou dont l’hôte n’est pas `127.0.0.1`/`localhost`, ou dont `(host, port)` ne correspond pas à `Host` lorsqu’il est présent (`Origin: null` est rejeté).
- `Origin` absent et `Referer` présent dont le schéma n’est pas `http`, l’hôte n’est pas `127.0.0.1`/`localhost`, ou `(host, port)` ne correspond pas à `Host` lorsqu’il est présent.

Enveloppe d’erreur `403 Forbidden` :
```json
{
  "error": {
    "code": "forbidden_origin",
    "message": "Cross-origin retry requests are forbidden"
  }
}
```

### Corps de requête (optionnel)

- Corps vide ou `{}` : comportement par défaut (`clear_local_handoff = true`).
- Corps JSON optionnel (taille maximale 1024 octets) :
  ```json
  {
    "clear_local_handoff": true
  }
  ```
- JSON invalide ou trop volumineux : `400 Bad Request` (`error.code = "invalid_request"`).

### Réponses

#### `202 Accepted` — Relance acceptée et planifiée
```json
{
  "queued": true,
  "issue_id": "69",
  "issue_identifier": "GH-69",
  "previous_state": "blocked",
  "cleared_local_handoff": false,
  "requested_at": "2026-12-11T15:00:00Z"
}
```
Valeurs de `previous_state` : `"blocked"`, `"retrying"`, `"local_handoff"`.

#### `404 Not Found` — Ticket inconnu
```json
{
  "error": {
    "code": "issue_not_found",
    "message": "Issue not found"
  }
}
```

#### `409 Conflict` — Ticket déjà actif ou non relançable
- Tentative déjà en cours :
  ```json
  {
    "error": {
      "code": "issue_already_running",
      "message": "Issue already has an active attempt"
    }
  }
  ```
- Ticket connu mais dans un état non relançable (ex. `review_ready`, `published`, `withdrawn`) ou marqueur de remise locale conservé (`clear_local_handoff: false`) :
  ```json
  {
    "error": {
      "code": "issue_not_retryable",
      "message": "Issue is not in a retryable state"
    }
  }
  ```

#### `500 Internal Server Error` — Échec de réarmement (ex. erreur FS sur `.git/meloetta-local-handoff`)
```json
{
  "error": {
    "code": "retry_failed",
    "message": "..."
  }
}
```

#### `503 Service Unavailable` — Orchestrateur indisponible / en arrêt
```json
{
  "error": {
    "code": "orchestrator_unavailable",
    "message": "Orchestrator is unavailable"
  }
}
```

## 2. Extension de `GET /api/v1/{issue_identifier}`

La réponse JSON ajoute le booléen :
- `retryable` (`boolean`) : `true` si et seulement si le ticket n’est pas actif (`running == null`) et se trouve dans un état relançable (échec définitif bloqué, relance planifiée, remise locale ou nettoyage en attente).

## 3. Journalisation structurée et fil d’activité

Lorsqu’une relance est acceptée, l’orchestrateur émet un événement structuré `tracing::info!` :
- `event = "operator_retry_requested"`
- `issue_id`, `issue_identifier`, `previous_state`, `cleared_local_handoff`, `attempt`

Le tableau de bord enregistre également l’événement `operator_retry_requested` dans la timeline d’activité du ticket (« Relance demandée par l’opérateur »).

## 4. Contrat UI (`dashboard/src/TicketDetail.jsx`)

- Le bouton **Relancer** est rendu uniquement lorsque le ticket est relançable (`detail.retryable === true`, avec repli compatible sur `!detail.running && (detail.retry || detail.last_result?.event === 'failed' || detail.last_result?.event === 'local_handoff')` si le champ est absent).
- Pendant l’envoi : bouton désactivé avec libellé `Relance en cours…` et `aria-busy="true"`.
- Après succès `202` : message de statut (`role="status"`) confirmant la prise en compte et la vérification au prochain cycle ; le flux SSE `/api/v1/events` reste ouvert et actif.
- Après erreur (`409`, `404`, `403`, `500`, `503` ou erreur réseau) : message d’alerte (`role="alert"`) clair en français basé sur le code d’erreur API.
