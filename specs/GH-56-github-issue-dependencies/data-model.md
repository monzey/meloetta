# Modèle de données — GH-56

| Entité ou champ | Règle |
| --- | --- |
| `Ticket.blocked_by` | Liste ordonnée par pages, vide quand la route renvoie une liste vide, quand la lecture est hors routage ou quand la route répond explicitement `501` à la première page. |
| `Blocker.id` | ID GitHub positif converti en chaîne. |
| `Blocker.identifier` | Numéro positif, présenté sous la forme `GH-N` dans le dépôt courant ou `owner/repo#N` dans un autre dépôt connu. Si le dépôt manque, `GH-N` est le libellé de repli et l’ID stable reste la référence de désambiguïsation. |
| `Blocker.state` | État non vide, avec orthographe GitHub préservée. La comparaison normalise la casse et les espaces. |
| `Ticket.dispatchable` | Pour un ticket enrichi, vrai si chaque bloqueur est terminal, y compris si la liste est vide. Les autres filtres de l’orchestrateur restent applicables. |

Une lecture réussie remplace la liste et recalcule l’éligibilité. La fermeture du dernier bloqueur permet le prochain lancement admissible. L’ajout d’un bloqueur actif fait passer l’issue à `dispatchable=false` et déclenche la réconciliation existante lors d’une actualisation réussie.
