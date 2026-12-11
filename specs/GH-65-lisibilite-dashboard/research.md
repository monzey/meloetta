# Choix de présentation GH-65

| Décision | Motif | Autre option examinée |
| --- | --- | --- |
| Utiliser les formats français natifs et des seuils explicites | Les abréviations, les arrondis et les changements d’unité sont testables. Sur la dernière tranche avant le million, plafonner l’arrondi à 999,9 k pour conserver le seuil. | Le format compact automatique peut passer au million avant le seuil voulu. |
| Réutiliser l’horloge de l’application | Les dates relatives se rafraîchissent même sans événement. L’extrapolation des durées cumulées reste conditionnée au direct. | Des minuteries propres à chaque carte multiplieraient les mises à jour. |
| Utiliser le total déclaré pour la part par agent et la somme entrée + sortie pour la barre bicolore | Le total déclaré peut différer des compteurs détaillés. Les deux représentations restent fidèles à leur mesure. | Recalculer le total à partir de la ventilation altérerait la métrique déclarée. |
| Rendre les barres en CSS, accompagnées de texte | Les proportions ne nécessitent aucune dépendance et le texte reste lisible indépendamment de la couleur. | Un graphique interactif dupliquerait les compteurs. |
| Compter les PR prêtes et échecs sur le dernier résultat de chaque ticket | L’instantané contient déjà cette information, y compris les échecs avec relance. | Une déduction depuis la CI confondrait exécution des checks et résultat du ticket. |
