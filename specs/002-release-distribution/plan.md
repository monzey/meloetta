# Plan de distribution

- Sur Ubuntu x86_64, utiliser Cargo avec le verrou existant, la cible Rust
  `x86_64-unknown-linux-musl` et le compilateur C musl pour les dépendances natives.
- Vérifier l’ELF avec `readelf`, exécuter `--help`, puis créer et contrôler
  l’archive et son fichier SHA-256.
- Utiliser GitHub CLI pour créer la release du tag existant avec les deux
  fichiers. Utiliser le jeton Actions fourni par GitHub avec `contents: write`.
- Documenter l’installation et la configuration en français.

## Constitution

Cargo reste responsable de la compilation et des tests. La recette locale
utilise devenv pour les tests. Les outils de publication sont limités à la CI
et aucune dépendance applicative ni interface Symphony ne change. Les contrôles
automatisés vérifient le format et l’exécution du binaire distribué.
