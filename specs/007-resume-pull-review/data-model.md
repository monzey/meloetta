# Modèle — GH-15

| Entité | Identité et contraintes |
| --- | --- |
| Routage | Un label non vide parmi les labels requis et un fichier de workflow CI configuré. |
| Issue | Numéro positif et identité GitHub du ticket, état ouvert, labels GitHub courants. |
| PR | Numéro positif, tête déterminée par le ticket, même dépôt de tête et de base, base configurée, état ouvert pour la lecture et la remise. |
| Version | SHA complet du HEAD local et publié, vérification CI de la PR pour ce même SHA avant remise. |
| Retour | Lien et corps des commentaires, état et SHA des revues, chemin, côté et lignes actuelles ou originales des fils non résolus. |

Une exécution travaille tant que le ticket est éligible. Pendant la remise, le créneau reste occupé jusqu’à la fin du processus. La disparition du label attend la fin de la remise. La transition réussie libère le créneau et conserve la copie. GitHub garde le label absent pendant la revue. Sa remise rend le ticket à nouveau éligible.
