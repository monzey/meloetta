# Décisions GH-54

## Dépôt d’échange

Récupérer la référence complète de la branche dans un dépôt nu privé sous la racine des copies. Réutiliser la configuration Git isolée de la publication, son helper éphémère et ses délais. Les sorties Git authentifiées sont écartées. Un fetch authentifié dans le clone local ou dans le dépôt du ticket élargirait l’accès du processus qui reçoit le jeton.

## Préparation et base de comparaison

Réutiliser le clone provisoire et son renommage après préparation. Lorsque l’opération est configurée, matérialiser uniquement l’arbre distant. Un reset explicite dans le répertoire provisoire accepte les branches divergentes. Garder la référence de départ pour le calcul des commits locaux, puisque les références d’origin décrivent le clone source. La référence de récupération d’un conflit de PR garde son cycle distinct.

## Échecs

Signaler toute erreur de synchronisation initiale par le motif stable `workspace_base_sync_failed`. Réutiliser la relance exponentielle et la suppression du répertoire provisoire. Appliquer le chemin d’annulation existant si la tentative est interrompue.
