# Modèle — GH-62

- **Publication remise en revue** — Identifiant canonique du ticket et cible de revue existante comprenant le numéro de PR, son URL et le SHA complet publié. Le marqueur de publication doit lier le ticket et ce SHA. Le service vérifie le dépôt, les branches, la propriété de la copie et son HEAD avant d’intervenir.
- **Relance de réactivation** — Relance de revue existante avec une indication de reprise après remise, absente par défaut dans les anciens fichiers. En cas de conflit confirmé, le service synchronise la base, vérifie le passage en brouillon et rétablit le label avant de réutiliser la relance de résolution.
