# Contrat de validation

La section facultative `validation` du workflow hôte contient `command` (liste d’arguments dont le premier est un exécutable absolu) et `timeout_ms` (millisecondes positives, 900000 par défaut). Le processus reçoit les arguments fixes puis le chemin absolu de la copie et le SHA complet. Il part de `/` avec un environnement vide. L’opérateur installe le lanceur et ses entrées hors des copies. Le lanceur est responsable de l’isolation du code du ticket, du checkout exact, de la suite et de la boucle locale.

| Code | Résultat |
| --- | --- |
| 0 | Suite réussie pour le SHA |
| 1 | Échec de la suite |
| 124 | Le bac à sable de validation ne démarre pas |
| 125 | La chaîne d’outils ou la copie jetable ne peut pas être préparée |
| 126 | Sonde TCP sur la boucle locale empêchée |
| Autres | Lanceur empêché ou interrompu |

L’outil `validate_ticket` accepte uniquement l’argument `commit` (SHA complet), dans le tour et le thread actifs. Le cas empêché répond avec la cause et met fin à la tentative. Quand le lanceur rend un code d’empêchement, la cause inclut la première ligne non vide dans les 512 premiers octets de sa sortie d’erreur, si elle existe. Le lanceur doit réserver cette ligne au diagnostic et la garder dépourvue de secrets. L’appel `github_publish` existant reste requis. Si la validation est configurée, il doit citer le SHA validé dans la tentative. Meloetta ajoute le résultat de la suite au résumé publié.

Le journal `publication_ready` indique le SHA publié et le lien de la PR. Le journal `validation_blocked` indique le ticket, la commande et la cause avant la mise en suspension.

`meloetta --workflow /chemin/WORKFLOW.md --resume GH-16` retire le marqueur du ticket de la racine configurée, puis quitte. Le service peut rester actif.
