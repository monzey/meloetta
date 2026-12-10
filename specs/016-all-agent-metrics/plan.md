# Plan — Suivre les métriques de tous les agents

## Résumé

Normaliser les compteurs d’Antigravity dans l’adaptateur, les agréger par agent dans l’orchestrateur, puis exposer et afficher ces cumuls avec les mesures de la tentative active.

## Contexte technique

Rust et Cargo pour le service, Axum pour l’API et le flux SSE, Svelte et Vite pour le tableau de bord. Les dépendances et la configuration devenv restent celles du dépôt. Les cumuls sont conservés en mémoire. Les tests utilisent le faux exécutable Antigravity, l’horloge Tokio, le routeur Axum et le rendu Svelte.

## Vérification de la constitution

- I — Symphony §4.1.6, §4.1.8 et §7.3 pour l’état des tentatives, §13.1 et §13.3–13.5 pour l’observation, §17.5–17.6 pour la validation. Le champ `codex_totals` garde sa portée Codex.
- II–III — Orchestration et adaptateurs en Rust. Vérifications Cargo et front dans devenv quand disponible.
- IV — La sémantique du flux Antigravity est interprétée dans son adaptateur. L’orchestrateur reçoit des compteurs absolus par tentative.
- V — Doubles locaux, horloge contrôlée et tests de rendu couvrent les scénarios nominaux, partiels, les fins d’échec et la bascule.

## Structure et phases

1. [Recherche](research.md) — Établir la sémantique des compteurs Antigravity et les règles de compatibilité.
2. [Modèle](data-model.md), [contrat](contracts/metrics.md) et [recette](quickstart.md) — Définir les projections HTTP et les règles de journalisation.
3. Implémenter et tester l’adaptateur dans `src/adapters/antigravity.rs`, l’agrégation dans `src/agent.rs` et `src/orchestrator.rs`, la projection dans `src/dashboard.rs` et le rendu dans `dashboard/src/`. Mettre à jour les contrats existants et le README.

La conception conserve la durée monotone, la réconciliation et les interfaces d’intégration de Meloetta. Aucun écart à la constitution.
