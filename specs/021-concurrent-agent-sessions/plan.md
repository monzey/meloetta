# Plan — Sessions concurrentes avec des limites par état

**Branche Git** — `GH-9` · **Date** — 2026-12-11 · [Spécification](spec.md)

## Résumé

Remplacer le créneau unique par un registre de tentatives. Le même contrôle de capacité s’applique
aux candidats et aux relances. La réconciliation met à jour chaque tentative avant les admissions
du cycle, et le suivi publie toutes les exécutions en cours.

## Contexte technique

Rust (édition 2024), Cargo et devenv. Le service utilise Tokio, les adaptateurs existants de
`Tracker` et `Agent`, la désérialisation YAML existante et le tableau de bord Axum. Les
tentatives et les relances restent en mémoire. Les tests utilisent les mêmes doubles locaux et
l’horloge Tokio contrôlée.

## Constitution

- I. La configuration et l’admission suivent Symphony §5.3.5 et §8.1–8.5. Les choix laissés au
  service sont détaillés dans [research.md](research.md).
- II et III. Le code est en Rust. Cargo valide les cibles du projet avec l’environnement devenv
  lorsque celui-ci est disponible.
- IV. La capacité, les arrêts et les relances sont gérés par l’orchestrateur, à travers les
  interfaces internes existantes.
- V. Les tests couvrent les admissions et les blocages, la libération, les transitions, le
  routage des événements et les arrêts indépendants.

Contrôle après conception validé. Les interfaces existantes suffisent et aucune dépendance
n’est nécessaire.

## Structure et phases

- `src/workflow.rs` et `tests/workflow.rs` — Plafonds, validation et normalisation.
- `src/orchestrator.rs` et `tests/orchestration.rs` — Registre des tentatives, admissions,
  réconciliation, relances et cycle de vie.
- `src/dashboard.rs` et `tests/orchestration.rs` — Projection des tentatives et métriques.
- `README.md` — Configuration pour l’opérateur.

La conception est décrite dans [research.md](research.md), [data-model.md](data-model.md) et
[le contrat de concurrence](contracts/concurrency.md). La validation suit
[quickstart.md](quickstart.md).
