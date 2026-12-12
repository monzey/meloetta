# Recherche GH-77

## Logs par job et redirection

Le [contrat GitHub Actions](https://docs.github.com/en/rest/actions/workflow-jobs?apiVersion=2022-11-28) décrit un log de job en texte brut et une redirection temporaire. Utiliser le client reqwest existant avec les redirections automatiques désactivées. Accepter une redirection HTTPS absolue sans identifiants dans l’URL, puis effectuer le GET signé sans jeton ni redirection supplémentaire. Le transport des tests peut utiliser HTTP entre adresses de bouclage lorsque l’API elle-même est configurée sur HTTP local. L’archive de run demanderait un traitement supplémentaire et donnerait accès à des logs hors des jobs sélectionnés.

## Choix des jobs et limites

Le filtre `latest` de la liste des jobs sélectionne la dernière exécution du run. Examiner jusqu’à cinq pages de cent jobs et arrêter dès que trois conclusions `failure` sont trouvées. Signaler une liste partielle si le plafond de parcours est atteint avant la sélection définitive, ou si une page échoue après une lecture réussie. Limiter la lecture à 2 Mio par job, y compris sans longueur déclarée, pour un maximum de 6 Mio cumulés de log brut. Écarter les réponses hors limite et les formats illisibles. Un téléchargement dispose de dix secondes. Les trois extraits totalisent au plus 12 Kio. Le téléchargement de logs par job permet de limiter les transferts indépendamment.

## Confidentialité

Utiliser les jetons tracker et publication ainsi que les clés d’agents connues de Meloetta pour le masquage exact, en complément du masquage générique existant. Nettoyer les séquences terminal et masquer sur le texte complet avant de sélectionner la fin du log. Reconstruire les liens de jobs avec les identifiants validés pour restituer une URL GitHub stable.
