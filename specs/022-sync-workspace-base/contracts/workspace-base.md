# Contrat de création

Avec `github_publish.base`, la préparation hôte lit la branche du même dépôt que la publication. Le clonage depuis `workspace.source` s’effectue dans un répertoire provisoire. Quand la synchronisation aboutit, `after_create` accède à une copie propre positionnée sur la branche distante.

En cas d’erreur, `workspace_base_sync_failed` identifie une tentative temporairement échouée dans les journaux et la file de relance. La copie du ticket devient disponible après une préparation réussie. Une copie appartenant déjà au ticket continue à être réutilisée avec son contenu et ses commits.
