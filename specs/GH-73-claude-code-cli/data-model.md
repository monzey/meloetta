# Données GH-73

- **Configuration Claude.** Exécutable résolu depuis un chemin absolu ou le PATH. Délai absolu strictement positif, inactivité désactivée pour une valeur inférieure ou égale à zéro, modèle optionnel non vide, mode de permission optionnel parmi les valeurs documentées.
- **Session.** Identifiant émis une seule fois par lancement. Chaque activité a un type, un résumé expurgé et éventuellement un état. Usage final exprimé en compteurs absolus et durée fournisseur facultative en millisecondes.
- **Résultat.** Remise locale, remise GitHub, publication en attente, échec transitoire, échec permanent, quota avec remise à zéro facultative ou annulation. Le service gère l’état persistant et la reprise.
