# Vérifier le rechargement — GH-5

Utiliser l’environnement Rust du dépôt avec Git sur le PATH. Les tests emploient des copies temporaires, des doubles et des identifiants fictifs.

- `devenv shell -- cargo test --locked --test orchestration workflow_reload` vérifie les changements du prompt, des réglages et de cadence, la réconciliation pendant une erreur, le blocage des premiers lancements et des relances, puis la reprise.
- `devenv shell -- cargo test --locked --bin meloetta` vérifie la validation des paramètres d’intégration au point d’entrée.
- `devenv shell -- cargo test --locked` vérifie les cibles du projet.
