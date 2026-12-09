# Décisions — GH-5

## Détection au sondage

Relire le contenu aux cycles de sondage, aux relances et avant les opérations de suivi entre les tours ou de programmation après une fin de session. Réutiliser la configuration validée si les octets sont identiques. La lecture au chemin couvre les remplacements atomiques sans dépendance de surveillance de fichiers. Le prochain sondage borne la détection quand le service est inactif.

## Validation avant activation

Appeler le même constructeur d’intégrations au démarrage et après une modification. La préparation réussie de l’ensemble permet son remplacement en une seule étape. La validation reste locale et suit les contrôles du démarrage. Le gestionnaire conserve l’état de ses limites de requêtes quand sa configuration reste identique. Une version invalide produit un diagnostic sans afficher son contenu.

## Sessions, relances et copies

La cadence change après un chargement réussi. Les échéances existantes sont conservées et les nouvelles utilisent les valeurs courantes. Une relance exigible reste en attente pendant une erreur. Les sessions gardent leurs paramètres et outils de lancement. En cas de changement de dépôt, le suivi des anciennes sessions conserve leur accès d’origine et les relances de l’ancien dépôt sont écartées. Le nettoyage conserve la racine utilisée par la tentative.
