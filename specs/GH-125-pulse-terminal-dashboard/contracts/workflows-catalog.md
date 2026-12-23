# Contrat — catalogue des workflows

## `GET /api/v1/workflows`

Exposé seulement par le routeur multi-workflows, à la racine de l’instance. Lecture seule, `Cache-Control: no-store`, `Content-Type: application/json`.

Absent du routeur mono-workflow : `GET /api/v1/workflows` continue d’être traité comme un identifiant de ticket inconnu (`404`, `issue_not_found`).

### Réponse 200

```json
{
  "version": "0.0.5",
  "draining": false,
  "slots": { "used": 1, "configured": 4 },
  "workflows": [
    {
      "rank": 1,
      "prefix": "/workflows/1/",
      "tracker": "owner/repo",
      "workflow_path": "/var/meloetta/WORKFLOW.md",
      "agents": ["codex", "claude"],
      "counts": { "running": 1, "retrying": 0, "ready": 2, "failed": 1 },
      "slots": { "used": 1, "configured": 2 },
      "tokens": {
        "input_tokens": 10,
        "output_tokens": 4,
        "total_tokens": 14,
        "seconds_running": 30.0
      },
      "activity": "GH-12 · $ cargo test",
      "draining": false
    }
  ]
}
```

`activity` vaut `null` sans tentative active ni relance. Le préfixe `$` indique une commande, `>` un outil. Les autres catégories restent en texte clair.

### Interdictions

Pas de champ `rate_limits`, pas de jeton, pas d’en-tête d’authentification, pas de variable d’environnement, pas de sortie brute de commande. Un secret présent dans une activité est déjà remplacé avant d’entrer dans le résumé.

## Instantané existant

`GET /api/v1/state` et les événements SSE `state` gagnent, sans retirer ni renommer de champ :

- `version` (chaîne)
- `slots` : `{ "used": <entier>, "configured": <entier> }`
- `workflow` : `null` ou `{ "tracker", "path", "agents" }`

## Actions inchangées

- `POST /api/v1/refresh`
- `POST /api/v1/drain`
- `POST /api/v1/{identifier}/retry`
- `GET /api/v1/state`
- `GET /api/v1/events`
- `GET /api/v1/{identifier}`

Le hub appelle `POST /workflows/1/api/v1/drain` pour l’instance. La vue opérations appelle `POST` relatif `api/v1/refresh` et `api/v1/drain`.

## Pages

- `GET /` et `GET /workflows/<rang>/` renvoient `index.html` du bundle, `Cache-Control: no-store`.
- `GET /assets/<nom>` reste à la racine de l’instance.
