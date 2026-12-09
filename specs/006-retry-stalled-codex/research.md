# Décisions pour GH-8

## Détection lors de la réconciliation

**Décision** — Initialiser une référence monotone au lancement du worker, puis la remplacer à réception
des activités de ce worker. Contrôler le dépassement strict à chaque cycle de réconciliation.

**Motif** — Symphony §8.5 spécifie ce cycle, la référence initiale et le dépassement strict.
Le délai de lecture existant protège aussi les premières requêtes adressées à l’app-server.

**Alternative examinée** — Un minuteur supplémentaire par tentative aurait une cadence différente
de la réconciliation. Le délai de silence de l’adaptateur couvre le flux du tour et conservera
sa responsabilité propre, conformément à §10.6.

## Événements et fin effective

**Décision** — Émettre l’activité dès le décodage d’un message JSON du protocole, pendant les requêtes
et les tours. Garder la tentative en cours après la demande d’arrêt. Programmer le délai d’échec
depuis l’événement de fin du worker. Un retrait confirmé pendant l’attente garde la priorité.
La confirmation d’une publication garde son résultat lorsqu’un arrêt intervient ensuite.

**Motif** — Le worker possède la préparation de la copie et le processus Codex. Sa fin délimite
le moment où la copie et le créneau sont réutilisables. L’émission sans payload évite de transmettre
du contenu protocolaire à l’orchestrateur. Le contrat de publication existant considère une publication
confirmée comme un passage en revue.

**Alternative examinée** — Libérer le créneau dès la demande d’arrêt permettrait de réutiliser
la copie pendant que le worker précédent s’arrête.
