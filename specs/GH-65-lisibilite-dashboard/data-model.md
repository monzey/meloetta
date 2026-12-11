# Données de présentation GH-65

- **Instantané** — `counts.running` et `counts.retrying` proviennent du serveur. `issues.length` compte les tickets suivis. Seuls les derniers résultats `review_ready`, `failed` et `retryable_failure` alimentent les deux compteurs de résultats.
- **Usage** — un compteur de tokens est un entier non négatif ou absent. Une absence reste distincte de zéro. Les secondes peuvent comporter une fraction.
- **Événement et échéance** — chaînes ISO existantes. L’horloge du navigateur actualise le temps relatif, et le compte à rebours arrondit les secondes restantes au supérieur.
- **Fichier Git** — les ajouts et suppressions sont des nombres non négatifs ou absents. Une absence d’un côté conserve le zéro affiché historiquement si l’autre côté est renseigné. Lorsque les deux sont absents, les statistiques ne s’affichent pas.
