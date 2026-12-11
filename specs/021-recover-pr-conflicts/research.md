# Décisions — GH-42

- **Garde-fous de publication** — Réutiliser la réponse REST vérifiée pour déterminer la fusion avant la CI. Le calcul en cours prime sur un conflit. Les états de la CI continuent à décrire uniquement la CI.
- **Transport** — Récupérer la branche entière dans un dépôt bare temporaire extérieur à la copie avec les paramètres de sécurité du push. Autoriser la progression de la base si elle contient le SHA observé et réessayer après une réécriture concurrente. Importer localement sans jeton dans un espace de refs dédié. Le clone source demeure indépendant de ce flux.
- **Reprise** — En cas d’échec de synchronisation, garder la réservation de suivi avec son backoff et relire la PR au prochain contrôle. Après un import réussi, utiliser le backoff de l’agent. Une fusion conserve le parent publié et le push fast-forward.
- **Prévention** — La synchronisation est déclenchée par le suivi d’un conflit. Le chemin de création initiale de la copie continue à utiliser sa source configurée.
