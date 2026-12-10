# Recherche — Suivre la CI des PR

| Décision | Motif | Autre approche envisagée |
| --- | --- | --- |
| Placer la vérification dans la file gérée par l’orchestrateur | Le ticket garde sa réservation et les contrôles peuvent se faire pendant l’exécution d’un autre ticket. | Une veille par agent consommerait le créneau. |
| Partager les contrôles de remise dans l’adaptateur GitHub | Le workflow, le numéro de PR et le SHA restent vérifiés avant toute mutation. Le retrait du label est rejouable. | Deux implémentations de la remise risqueraient de diverger. |
| Suivre à cadence bornée et appliquer les temporisations GitHub au client de publication partagé | La fréquence reste indépendante du polling des issues. Les réponses temporaires conservent le dernier état CI. | Une lecture de CI sur chaque tick rendrait la charge dépendante du workflow. |
| Reprendre le flux existant si le SHA change | L’agent peut vérifier la publication depuis la copie et consulter les retours de revue. | Suivre automatiquement tout nouveau SHA admettrait une version encore non vérifiée. |

Sources GitHub utiles à l’adaptateur. [Sélection des runs par workflow](https://docs.github.com/en/rest/actions/workflow-runs#list-workflow-runs-for-a-workflow), [limites REST](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api).
