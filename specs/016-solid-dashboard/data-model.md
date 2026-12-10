# Modèle de données — Tableau de bord

Les champs publics sont ceux du [tableau de bord existant](../011-live-dashboard/data-model.md).

- L’instantané est absent avant la première réponse. Chaque événement `state` fournit un instantané complet.
- Les lignes de chaque liste sont identifiées par `issue_id`. La CI et les détails de publication ou de quota suivent les champs optionnels du serveur.
- La connexion passe de `loading` à `live` au premier événement. Un échec initial ou une coupure du flux passe à `reconnecting`, puis le prochain événement rétablit `live`.
- L’heure du client est actualisée à la réception d’un instantané puis toutes les secondes. La durée est corrigée selon l’âge de l’instantané si une tentative Codex est active en direct. Les relances utilisent `due_at` et un compte à rebours borné à zéro.
