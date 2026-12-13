# Modèle — GH-72

| Entité | Champs et contraintes |
| --- | --- |
| Instantané | `version` vaut 1. `scope` est une empreinte SHA-256 du workflow et du dépôt. |
| Cumuls | Par type d’agent, `input_tokens`, `output_tokens`, `total_tokens` entiers non négatifs et `seconds_running` durée terminée finie et non négative. |
| Résultat | `issue_id`, `issue_identifier`, `issue_title`, `issue_url` facultatif, `last_event`, `last_result` et `review` facultative. Au plus 50 tickets uniques, du résultat le plus récent au plus ancien. |
| Événement | Code d’événement et horodatage. Diagnostic libre exclu. |
| Revue | Lien de PR, SHA et statut de remise, avec état de CI facultatif (statut, horodatage et lien d’exécution). |

Les liens conservés passent par le filtrage HTTP(S) du tableau de bord et sont
dépourvus de données d’authentification, de requête et de fragment. Les données
d’activité, taux de quota, chemins de copies et identifiants de session sont
exclus.
