# Décisions techniques

## Demande d’arrêt

Un canal Tokio `watch` mémorise la demande et réveille la boucle. Cette demande
peut aussi être vérifiée après une lecture asynchrone, avant d’autoriser du
travail. Une commande ordinaire en file d’attente aurait retardé la demande
derrière des événements de session et des lectures de planification.

## Limite de tour

La réponse à l’événement de fin de tour distingue la permission de continuer,
la fin normale et les erreurs de réconciliation. Codex peut donc quitter sa
boucle proprement, avec le résultat de publication habituel. Le canal
d’annulation reste réservé aux interruptions et à la réconciliation.

## Réponse HTTP et sortie

L’API attend le premier instantané qui confirme le drain. Le serveur termine
l’envoi des réponses en cours après la sortie de l’orchestrateur avec une
attente bornée. L’abandon immédiat du serveur pouvait perdre le `202` à vide.
Les flux SSE prennent fin à la fermeture de leur projection.

## Reprise

Les relances et suivis de CI restent dans le stockage existant. Les résultats
des tentatives peuvent ajouter des entrées pendant le drain. Le mode d’arrêt
reste en mémoire, ce qui permet la reprise normale au prochain lancement.
