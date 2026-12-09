# Contrat — Liste des tickets par état

La lecture utilise `GET /repos/{owner}/{repo}/issues` avec la permission de lecture des issues du dépôt. Le premier appel demande `state=closed&per_page=100` au démarrage et `state=open&per_page=100` au sondage. Une liste d’états vide renvoie zéro ticket sans requête. [GitHub REST — Liste des issues d’un dépôt](https://docs.github.com/en/rest/issues/issues#list-repository-issues)

L’adaptateur suit les pages suivantes avec le contrôle d’origine existant. Il exclut les pull requests, normalise les tickets, conserve les états demandés et renvoie la liste complète. Une erreur de requête, de pagination ou de décodage fait échouer la liste entière selon le mécanisme de diagnostic existant.

Un échec de la liste de démarrage déclenche un événement d’avertissement et le premier sondage se poursuit. Les erreurs individuelles de nettoyage utilisent les avertissements existants.
