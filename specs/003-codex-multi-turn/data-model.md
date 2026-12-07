# Modèle GH-4

| Entité | Données et invariants |
| --- | --- |
| Tentative | Clé et copie existantes. Plafond strictement positif, capturé au lancement. |
| Session | Un processus et un identifiant de thread par tentative. |
| Tour | Position de 1 au plafond, identifiant retourné par Codex et événement de session distinct. |
| Relecture | Ticket courant et réponse unique autorisant le passage, confirmant un retrait ou signalant un échec transitoire. |

Après tout succès, relire. Après retrait, échec ou plafond atteint, arrêter le processus. Le nettoyage terminal attend l’arrêt effectif.
