# Modèle de reprise

| Entité | Champs et contraintes |
| --- | --- |
| Instantané | Version connue, listes indépendantes de relances et de quotas. |
| Relance | Identité et périmètre non vides, référence tracker opaque et validée localement par l’adaptateur, tentative entière non négative, échéance UTC valide, motif non vide, chemin de copie conforme à la racine configurée. |
| Contexte | Agent précédent connu avec motif et étape éventuelle de publication, ou cible de revue et compteur d’erreurs, ou contexte de récupération Git/CI selon la situation. |
| Quota | Agent connu, échéance UTC valide. Seules les suspensions futures sont restaurées. |

Une tentative active produit une entrée de reprise pour la prochaine tentative. Un suivi de revue exploitable conserve sa cible et réutilise la vérification de l’adaptateur. Une relance en attente reste revendiquée jusqu’à revalidation et décision. Une relance consommée est remplacée par la tentative ou le prochain délai, ou retirée si le ticket sort de la file.
