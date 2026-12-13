# Données — Modèle Codex

| Champ | Type | Défaut | Validation |
| --- | --- | --- | --- |
| `CodexSettings.model` | `Option<String>` | `None` si omis ou `null` | Une chaîne doit contenir au moins un caractère autre qu’un blanc. Une valeur d’un autre type est rejetée, avec `null` traité comme une omission. |

Une valeur valide est conservée telle quelle. Les sessions utilisent les réglages de leur lancement. Le service adopte une nouvelle configuration après validation complète et conserve la dernière version valide si le chargement échoue.
