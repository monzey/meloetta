# Données de lancement — GH-34

## Arguments résolus

| Champ | Règle |
| --- | --- |
| Chemin du workflow | Un seul chemin natif reçu par argument positionnel ou par `--workflow`, avec `WORKFLOW.md` par défaut. |
| Port du tableau de bord | Entier facultatif entre 0 et 65535 inclus. Le port CLI prime sur le port du workflow. |

Les arguments sont validés avant la lecture. Lorsque l’analyse réussit, le
fichier sélectionné est lu et validé par le chargeur de workflow existant.
