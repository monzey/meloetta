# Modèle GH-106

| Entité | Identité et contraintes |
| --- | --- |
| Workflow | « Chemin canonique unique » et « racine de copies disjointe des autres racines et sources ». Conserve ses adaptateurs et ses paramètres. |
| Tracker | « Dépôt comparé sans distinction de casse ». Plusieurs workflows peuvent y lire le même ticket. |
| Ticket | « Couple du dépôt et de l’identifiant opaque ». Le numéro reste lisible et inchangé dans le prompt. |
| Réservation | « Au plus un workflow admis par ticket ». Dure de l’admission à la fin de la tentative ou de ses reprises. |
| Relance | « Associée au workflow et à la copie enregistrés ». Attend la revalidation du ticket et, si nécessaire, la disparition de l’ambiguïté. |
| Autorisation de lancement | « Au plus le plafond global d’agents ». Reste détenue du lancement à la fin de l’agent. |

Un candidat correspondant à plusieurs règles demeure en attente. Un agent
qui observe cette évolution s’arrête et son workflow conserve la relance. La
relance est retirée si le ticket perd l’éligibilité dans ce workflow, rendant
possible une nouvelle admission par le workflow désigné par les labels.
