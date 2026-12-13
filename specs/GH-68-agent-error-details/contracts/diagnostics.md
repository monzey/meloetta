# Contrat GH-68

- Journal `attempt_finished` avec `issue_id`, `issue_identifier`, `session_id` si connu et `error_detail` si disponible.
- `GET /api/v1/{issue_identifier}` renvoie `last_error`, chaîne ou valeur nulle. Le panneau Détails masque la section si la valeur est nulle.
- Le commentaire activé cite le diagnostic pour un blocage définitif. Les trois surfaces reçoivent un texte expurgé et borné.
