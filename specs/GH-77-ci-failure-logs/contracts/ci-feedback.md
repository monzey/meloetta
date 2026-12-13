# Contrat — Diagnostic CI dans github_review_feedback

Ce complément au [contrat de revue](../../007-resume-pull-review/contracts/github-review.md) conserve l’entrée objet vide et ajoute `ci` pour une PR ouverte suivie.

- `ci.status` vaut `pending`, `success`, `failed`, `unknown` ou `unavailable`.
- `ci.run_url` est le lien du run retenu ou une valeur nulle.
- Pour `failed`, `ci.failed_jobs` contient au plus trois jobs dans l’ordre `failure`, `timed_out`, `cancelled`. `ci.jobs_status` vaut `available`, `partial` ou `unavailable`, selon le résultat de la lecture des jobs.
- Chaque job contient `name`, `conclusion`, `step` (nom ou valeur nulle), `url` et `log`.
- `log.status` vaut `available` avec `excerpt` et `truncated`, ou `unavailable`. L’extrait contient au plus 40 lignes et 4 Kio UTF-8, pour un maximum cumulé de 12 Kio.
- Le diagnostic utilise la permission `actions: read`. Un job reste visible en cas de refus, d’expiration ou de dépassement des limites de son log. Les commentaires, revues et fils restent disponibles lorsque le diagnostic est inaccessible.
