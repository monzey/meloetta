# Modèle GH-68

- Contexte de tentative avec valeurs de secrets effectives. Usage interne à l’expurgation.
- Issue de tentative avec classification existante et extrait facultatif. L’extrait contient au plus 500 caractères Unicode après expurgation et filtrage des contrôles.
- Projection du ticket avec un dernier résultat et un diagnostic facultatif. Chaque nouveau résultat remplace les deux valeurs. Une relance en attente conserve le dernier résultat.
- Rapport de blocage avec priorité à l’extrait de la tentative, puis au repli issu de l’activité.
