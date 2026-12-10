# Plan — Reprendre un ticket après épuisement d’un quota

**Branche** — `meloetta/GH-28` · [Spécification](spec.md)

## Contexte technique

Rust, Tokio et les adaptateurs existants. Configuration dans `src/workflow.rs` et assemblage dans `src/main.rs`. Le contrat `Agent` transporte l’agent choisi et le résultat typé. La boucle de `src/orchestrator.rs` conserve le créneau unique et les règles de réconciliation. Aucun ajout de dépendance.

## Conformité à la constitution

- **I** — Les §§ 5.3 et 6 de Symphony couvrent la configuration et le rechargement. Les §§ 7.4 et 8 couvrent la sérialisation des tentatives, les reprises et la réconciliation. Le quota explicite est une attente de disponibilité propre à Meloetta. Le backoff du § 8.4 reste applicable aux échecs ordinaires. Les §§ 10.3, 13 et 17 couvrent l’arrêt, les diagnostics et la validation.
- **II–III** — Implémentation Rust et suite Cargo dans devenv quand disponible.
- **IV** — Les détails de quota restent dans les adaptateurs. Les outils GitHub conservent les contrôles d’accès et de CI existants.
- **V** — Vérifications par faux exécutables, horloge contrôlée, copies Git et réponses GitHub simulées.

## Phases

1. [Recherche](research.md) — Signaux explicites de quota, échéances et accès aux outils.
2. [Modèle](data-model.md), [contrat](contracts/workflow.md) et [validation](quickstart.md) — Définir les données de reprise et les comportements exposés.
3. Implémentation — Adapter `src/agent.rs`, `src/workflow.rs`, `src/main.rs`, les deux adaptateurs et l’ordonnanceur. Projeter les données dans `src/dashboard.rs` et `dashboard/src/App.svelte`. Tester via `tests/workflow.rs`, `tests/orchestration.rs`, les contrats d’adaptateur et les tests de publication GitHub.

## Vérification après conception

Les reprises passent par les contrôles d’éligibilité existants. Une nouvelle tentative attend l’arrêt de la précédente et utilise la copie active. Les appels GitHub de chaque adaptateur utilisent la même logique de publication. Les informations affichées proviennent d’événements typés et de délais calculés par Meloetta.
