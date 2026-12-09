# Spécification de fonctionnalité — Valider un ticket jusqu’à la PR

**Ticket** GH-16

**Demande** Suite de GH-12 après le blocage de GH-10 à l’ouverture d’un socket TCP local.

## Scénarios et validation

### US1 — Demander la validation et remettre le commit en revue (P1)

Le mainteneur veut recevoir une PR pour le commit qui a passé la suite requise, y compris les tests qui démarrent un faux serveur local.

**Test indépendant** — Demander la validation côté Meloetta puis demander la publication du même commit avec les doubles de l’app-server et de GitHub.

1. Quand la suite configurée réussit, le workflow reçoit son succès pour le SHA demandé. Une demande explicite permet de publier ce commit et renvoie le lien de la PR ouverte ou réutilisée.
2. Si la suite échoue ou si aucune réussite ne correspond au SHA demandé, la demande de publication est refusée avant toute écriture distante. Le workflow peut corriger un échec ordinaire et faire valider le nouveau commit.
3. Les commandes ordinaires de Codex conservent leur politique réseau. La validation donne accès à la suite choisie par l’opérateur.

### US2 — Suspendre une tentative quand la validation est empêchée (P1)

L’opérateur veut retrouver la copie et le diagnostic sans que les relances occupent à nouveau le créneau.

**Test indépendant** — Simuler un lanceur empêché d’ouvrir un socket local. Observer le résultat, le journal et l’exécution du ticket suivant, puis relancer le service et lever la suspension.

1. Le workflow reçoit le blocage. Meloetta journalise le ticket, la commande et la cause, libère le créneau et conserve la copie. L’issue reste ouverte et aucune publication n’a lieu.
2. La suspension s’applique aux scrutations suivantes et persiste après redémarrage. Une action opérateur ciblée rend le ticket à nouveau éligible s’il satisfait aux règles habituelles.

### Cas limites

- Une installation sans validation configurée conserve le parcours de publication de GH-12.
- Une demande hors session, un SHA mal formé ou différent du HEAD, ou une tentative de substituer la commande à exécuter est refusée.
- Une interruption de l’app-server après réception du blocage ne transforme pas le blocage en relance.
- Une annulation ou un délai dépassé termine le lanceur. Un délai dépassé suspend le ticket.
- Si le gestionnaire confirme la fermeture du ticket pendant la tentative, le nettoyage terminal s’applique après l’arrêt effectif. La suspension s’applique encore si ce ticket est rouvert.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le workflow peut demander la suite requise configurée sur l’hôte pour le commit courant de la copie. Le lanceur permet les tests sur la boucle locale et les commandes ordinaires de Codex conservent le réseau externe désactivé.
- **FR-002** — Le workflow reçoit le succès, l’échec de la suite ou l’empêchement, avec le SHA ou la cause. La demande ne peut pas modifier la suite, l’environnement ou le périmètre.
- **FR-003** — Avec la validation configurée, seule une réussite obtenue dans la tentative pour le SHA demandé permet de publier. La publication renvoie et journalise le lien de la PR et laisse l’issue ouverte.
- **FR-004** — Un empêchement journalise le ticket, la commande et la cause, conserve la copie tant que l’issue reste ouverte, libère le créneau et suspend les relances jusqu’à une reprise opérateur explicite. Aucune publication ne se produit.
- **FR-005** — Couvrir les parcours avec des doubles locaux et documenter la recette depuis l’hôte. Sur un ticket réel de recette, consigner le résultat de la validation et le lien de la PR si l’instance permet le parcours.

### Entités principales

- **Validation** — Suite définie par l’opérateur, demande liée au ticket et au commit, résultat distinguant réussite, échec et empêchement.
- **Suspension de validation** — État local du ticket, conservé dans la racine des copies jusqu’à la reprise explicite.

## Critères de réussite

- **SC-001** — Un succès permet la remise en revue du SHA validé, avec un lien de PR. Les demandes anticipées ou portant sur un autre SHA entraînent zéro écriture distante.
- **SC-002** — Un empêchement produit un journal avec les trois champs demandés, zéro publication et zéro relance automatique, même après redémarrage. Un autre ticket peut démarrer et la reprise ciblée réutilise la copie.
- **SC-003** — Les doubles vérifient les deux parcours. La recette hôte permet de vérifier les contrôles avec boucle locale et de relever le lien de la PR sur une instance équipée.

## Hypothèses et conformité

- L’opérateur configure un lanceur approuvé hors de la copie et prépare ses dépendances.
- Symphony §§ 8.4, 8.5 et 10.6 s’appliquent aux relances et à la réconciliation. Les §§ 11.5, 13 et 17 s’appliquent à l’outil hôte, aux journaux et aux vérifications.
