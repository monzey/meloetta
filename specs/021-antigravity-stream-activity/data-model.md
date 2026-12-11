# État transitoire des réponses

| Donnée | Règle |
| --- | --- |
| Index natif | Entier facultatif. Seules les mises à jour indexées alimentent l’agrégation. |
| Texte par réponse | Préfixe UTF-8 d’au plus 16 Kio de texte brut par réponse. À la coupure, écarter un mot entamé. |
| Réponses ouvertes | Au plus 50 réponses simultanées. Évincer la plus ancienne réponse ouverte au débordement. |
| Aperçu pendant la réponse | Assainir les mots complets. Publier le compte rendu seulement si l’aperçu change. |
| Clôture | Retirer le texte en attente, ajouter le dernier fragment éventuel et projeter une étape et un compte rendu assainis. Une trame complète `DONE` se suffit à elle-même. |

La durée de vie de l’état suit le flux de la tentative. Les représentations
`ActivityStep` et `SessionEvent::Activity` sont celles de GH-40.
