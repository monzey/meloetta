# Choix de conception — GH-7

## Lecture par états

Réutiliser la liste paginée des issues du dépôt pour les états actifs et terminaux. L’API de dépôt accepte `state=open` et `state=closed`. Le statut terminal est confirmé sur le ticket normalisé. Les étiquettes servent au dispatch et un ticket fermé peut les avoir perdues. La liste terminale est indépendante du routage. Lire uniquement les candidats éligibles manquerait les tickets fermés. [GitHub REST — Liste des issues d’un dépôt](https://docs.github.com/en/rest/issues/issues#list-repository-issues)

## Ordre et échecs

Effectuer une tentative au démarrage avant de programmer le premier sondage. Une demande d’arrêt peut interrompre cette lecture. Une erreur de liste, y compris au milieu de la pagination, laisse toutes les copies en place. Nettoyer page par page exposerait les copies à un résultat partiel.

Le nettoyage utilise les mêmes vérifications de chemin, de propriétaire et de reprise d’une suppression interrompue que la réconciliation. Refuser une copie ne bloque pas la suivante. L’orchestrateur conserve le suivi existant des nettoyages échoués si un ticket redevient éligible.
