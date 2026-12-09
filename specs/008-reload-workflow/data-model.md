# États du rechargement — GH-5

- **Source** — Chemin du workflow et « dernier contenu validé » utilisé pour reconnaître une version déjà contrôlée.
- **Configuration active** — Instructions et réglages validés avec l’espace de travail, le gestionnaire et l’agent correspondants. « Remplacement uniquement après validation complète ».
- **Cycle** — « Aucun lancement si la lecture ou la validation échoue ». La configuration active permet alors de réconcilier.
- **Session et relance** — Conservent « dépôt et copie de la tentative » pour le suivi et le nettoyage. Une relance encore applicable garde son échéance et son numéro pendant une erreur.
