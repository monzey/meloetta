# Contrat — github_publish

L'app-server déclare une fonction `github_publish` lorsque `github_publish.base` est configurée et que Meloetta dispose du jeton hôte dédié. La base doit être une branche Git valide hors des noms réservés `meloetta` et `meloetta/*`, quelle que soit la casse. Seuls le thread et le tour actifs peuvent l'appeler.

| Entrée requise | Valeur |
| --- | --- |
| `commit` | SHA-1 complet (40 chiffres hexadécimaux minuscules) du HEAD vérifié |
| `summary` | Résumé non blanc, 4000 caractères au maximum |
| `checks` | Vérifications réussies, texte non blanc de 4000 caractères au maximum |

Tout autre champ est rejeté. Le dépôt, la base, la branche du ticket, le chemin de copie et l'identité de l'issue proviennent du contexte hôte.

`success: true` contient le lien canonique de la PR. `success: false` contient une étape (`request`, `workspace`, `destination`, `find_pr`, `push`, `create_pr`, `update_pr`) et un motif exploitable. Les résultats utilisent les éléments `inputText` du protocole.

Une PR confirmée par GitHub marque la remise en revue. Les appels suivants dans la même tentative échouent à l'étape `request` avant toute écriture. Si l'app-server quitte ou ferme son entrée avant la réception du résultat, le lien reste dans le journal hôte et la tentative se termine sans continuation.

Le seul refspec écrit cible `refs/heads/meloetta/GH-<numéro>`. Le push refuse les réécritures. La PR est créée si nécessaire, avec le lien de l'issue et les contrôles. L'outil laisse l'issue ouverte. Une PR ouverte correspondant aux mêmes dépôt, tête et base est réutilisée. Une PR ouverte de la même tête vers une autre base bloque le push. Les erreurs Git et HTTP sont résumées par étape, avec le statut HTTP lorsqu'il est disponible. La limitation de débit déclenche un échec explicite et laisse la reprise à une nouvelle demande.

La description contient une section gérée par Meloetta avec le lien de l'issue, le SHA publié et les vérifications. Après le push, l'outil relit la PR réutilisée, revérifie son périmètre et actualise cette section si son contenu diffère. Un échec `update_pr` se reprend avec la même demande. La reprise préserve le texte hors de la section gérée dans la description relue et ne réécrit pas une description déjà à jour.

La relecture doit renvoyer le champ `body` avec une chaîne ou la valeur `null` pour une description vide. Un champ absent ou d'un autre type entraîne un échec `update_pr` avant toute modification de la description.

Après le push, la relecture et les réponses de création et d'actualisation doivent présenter le SHA demandé dans `head.sha`. Un SHA absent ou différent entraîne un échec `create_pr` ou `update_pr` selon l'opération. Lors de la relecture, cet échec intervient avant toute modification de la description.
