# Données de test GH-78

- **Fixture versionnée** — Script exécutable partagé que les tests lisent et lancent.
- **Répertoire de scénario** — Répertoire temporaire propre au test. Il contient les données de scénario, les résultats observés et, quand nécessaire, un lien vers la fixture.
- **Marqueur du hook** — Fichier créé près du lien uniquement si le hook est lancé. Son absence est vérifiée par le test d’espace de travail.

Le répertoire temporaire et ses liens sont supprimés à la fin du test. Aucun modèle de production ni contrat externe ne change.
