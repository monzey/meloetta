# Vérifier GH-42

Dans devenv, construire le tableau de bord et lancer les tests avec Git, Rust et Node disponibles.

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked
```

- Les tests de l’adaptateur simulent le calcul en cours, le conflit et une publication devenue obsolète. Ils utilisent des dépôts Git locaux pour vérifier l’import, l’échec temporaire, la résolution et l’avance rapide.
- Les tests d’orchestration observent le motif de conflit, un échec d’import sans lancement, la synchronisation réussie et le prompt de résolution après backoff.
- Les tests du tableau de bord vérifient le libellé et la présentation comme reprise d’agent.
