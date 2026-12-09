# Contrat — Observation locale

| Méthode et route | Réponse |
| --- | --- |
| GET / | Page HTML compilée |
| GET /api/v1/state | JSON avec `generated_at`, `counts`, `running`, `retrying`, `issues` et `codex_totals` |
| GET /api/v1/{issue_identifier} | JSON avec le ticket, son dernier résultat, sa tentative ou relance éventuelle |
| GET /api/v1/events | Flux SSE avec un événement `state` JSON du format global à la connexion et lors des changements |

Un ticket inconnu renvoie 404 avec `{"error":{"code":"issue_not_found","message":"Issue not found"}}`. Les représentations publiques excluent les données brutes des intégrations. Les dates sont au format RFC 3339. Une CI sans observation est représentée par `null`. Les routes utilisent la même origine et l’adresse d’écoute est `127.0.0.1`.

`--port <0..65535>` prime sur `server.port`. L’absence des deux désactive le serveur. Le port 0 demande une adresse éphémère. L’adresse effective est journalisée au démarrage. Si l’ouverture échoue, l’erreur est journalisée et l’orchestration continue.
