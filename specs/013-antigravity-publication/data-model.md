# Modèle — Publication Antigravity

- **Canal de tentative** — Socket Unix dans un répertoire privé temporaire. Le processus hôte détient le ticket, la copie et le publisher. La requête contient uniquement le nom de l’outil et son objet d’arguments.
- **Demande** — Les champs, les limites et le SHA courant suivent le contrat GitHub existant. Les options de dépôt, de ticket et de branche ne font pas partie de la demande.
- **Résultat** — Un indicateur de réussite et un texte. Le texte contient le lien, les retours de revue ou le diagnostic. Avec revue, une publication réussie mène à une attente tant que la remise n’est pas confirmée.
