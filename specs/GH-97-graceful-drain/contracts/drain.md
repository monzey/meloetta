# Interfaces opérateur

- `SIGUSR1` demande l’arrêt progressif. `SIGINT` et `SIGTERM` commandent
  l’arrêt immédiat, y compris pendant le drain.
- `POST /api/v1/drain` répond `202` avec
  `{"draining":true,"active_attempts":0}` si le service est au repos. En
  activité, `active_attempts` donne le nombre de tentatives encore suivies
  dans l’instantané de confirmation.
- La vérification d’origine et la limite du corps suivent `POST /api/v1/refresh`.
  Corps vide ou objet JSON vide. Les autres corps reçoivent `400`. Une demande
  cross-origin reçoit `403` et une autre méthode `405` avec `Allow: POST`.
  Un orchestrateur indisponible reçoit le traitement `503` habituel.
- `GET /api/v1/state` et les événements SSE `state` ajoutent le booléen
  `draining`, initialement `false`.
- Les événements de journal sont `drain_requested` et `drain_completed`.
