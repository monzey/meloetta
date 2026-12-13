# Modèle de données — Profil Antigravity

| Champ | Type | Contrainte |
| --- | --- | --- |
| `antigravity.mode` | Chaîne optionnelle | Si présent, exactement `accept-edits` ou `auto`. |
| `antigravity.model` | Chaîne optionnelle | Si présent, au moins un caractère hors espace. La chaîne est transmise telle quelle. |

Les champs omis n’ont aucune valeur côté Meloetta. Les types YAML autres qu’une chaîne, y compris les valeurs nulles explicites, sont invalides.

Une nouvelle configuration valide remplace le profil pour les futures tentatives. Une configuration invalide conserve le dernier profil valide pour la réconciliation. Chaque tentative en cours garde les paramètres avec lesquels elle a démarré.
