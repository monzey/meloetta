# Contrat des journaux de métriques — GH-11

Meloetta émet `event = "session_metrics"` au niveau INFO à chaque notification exploitable de télémétrie et à la fin de chaque tentative. Les champs sont accessibles sous `fields` dans les journaux JSON.

| Champ | Valeur |
| --- | --- |
| `issue_id`, `issue_identifier`, `attempt_key` | Identifiants du ticket et de la tentative à l’origine du journal. |
| `session_id` | Identifiant du dernier tour démarré, dès qu’il est connu. |
| `input_tokens`, `output_tokens`, `total_tokens` | Compteurs agrégés depuis le démarrage du service. |
| `seconds_running` | Durée agrégée depuis le démarrage du service, en secondes avec fraction. |
| `rate_limits` | Dernier objet de limite disponible, sérialisé en texte JSON. Champ absent tant que le service n’en a reçu aucun. |

L’événement existant `attempt_finished` expose également `duration_seconds`, la durée de la tentative qui vient de se terminer. Seuls les champs de télémétrie retenus sont journalisés.
