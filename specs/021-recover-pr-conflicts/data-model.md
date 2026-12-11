# Modèle — GH-42

- **Conflit** — Branche de base égale à la base configurée et SHA de base Git complet (40 hexadécimaux minuscules). Associé à la cible de revue déjà vérifiée.
- **Base synchronisée** — Référence locale `refs/remotes/meloetta/<base>` pointant sur le sommet récupéré. Le sommet contient le SHA de base observé.
- **Suivi en erreur temporaire** — Ticket et SHA publiés toujours réservés, compteur d’erreurs et date du prochain contrôle.
- **Reprise de fusion** — Chemin de la copie déjà utilisée et référence synchronisée, avec `publication_only = false`. Le contexte accompagne les tentatives de résolution jusqu’à une nouvelle publication vérifiée ou un changement de configuration de publication.
