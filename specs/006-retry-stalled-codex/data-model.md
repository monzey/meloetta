# Modèle de données GH-8

| Entité | Champs et contraintes |
| --- | --- |
| Configuration Codex | `stall_timeout_ms` est un entier signé en millisecondes, par défaut 300 000. Toute valeur inférieure ou égale à zéro désactive ce contrôle. |
| Tentative active | Clé unique dans l’instance. Instant de référence monotone, initialisé au lancement puis remplacé à chaque activité de la même clé. Motif d’arrêt facultatif, inactivité ou retrait avec indication d’état terminal. |
| Activité agent | Clé de tentative. Aucun contenu du message Codex. |
| Relance existante | Ticket, numéro de tentative et échéance. Motif `agent_stalled` journalisé lors de sa programmation après la fin effective. |

La tentative passe de active à en cours d’arrêt au premier cycle où l’inactivité dépasse le seuil.
Pendant l’arrêt, le créneau reste occupé et un retrait confirmé peut remplacer le motif initial.
L’événement de fin libère le créneau et déclenche la relance, le traitement du retrait ou la mise en revue
selon le résultat applicable.
