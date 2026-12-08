# Données — Publier une pull request

| Entité | Champs et invariants |
| --- | --- |
| Contexte | Ticket normalisé et copie autonome fournie par Meloetta, thread et tour actifs. Le numéro GitHub positif correspond à l'identifiant du ticket. |
| Destination | Dépôt du tracker, base Git valide hors de l'espace réservé (`meloetta` et `meloetta/`, sans distinction de casse), tête dérivée du numéro. Dépôt et base vérifiés auprès de GitHub avant écriture. |
| Demande | Schéma fermé. `commit` est le SHA-1 complet (40 chiffres hexadécimaux minuscules) du HEAD. `summary` et `checks` sont des chaînes non blanches d'au plus 4000 caractères chacune. |
| Description de revue | Lien de l'issue, SHA, résumé et vérifications dans une section gérée. Le texte en dehors de cette section est préservé lors d'une actualisation. |
| Résultat | Lien canonique vers le numéro positif d'une PR ouverte qui correspond à la destination, ou étape et motif sans données sensibles. |

Une demande valide passe de la validation de la copie et de la destination au push, puis à la création ou à la réutilisation de la PR. La demande peut être rejouée après chaque échec. La branche dédiée ne change pas et le commit reste dans la copie.
