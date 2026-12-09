# Contrat de configuration GH-8

Le front matter de `WORKFLOW.md` accepte `codex.stall_timeout_ms`.

| Valeur | Effet |
| --- | --- |
| Champ absent | Contrôle d’inactivité à 300 000 ms. |
| Entier positif | Arrêt demandé au premier contrôle où le temps depuis le lancement ou la dernière activité dépasse la valeur. |
| Entier inférieur ou égal à zéro | Contrôle d’inactivité désactivé. |
| Valeur non entière | Configuration invalide. |

`codex.read_timeout_ms` et `codex.turn_timeout_ms` continuent de s’appliquer dans l’adaptateur.
