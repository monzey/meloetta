# Implementation Plan — GH-143

## Summary
Réconcilier la projection au démarrage, au changement de périmètre et au poll.
Dédupliquer le hub et limiter la file aux quatre catégories opérationnelles.

## Technical Context
Rust, Tokio et futures-util existants. Interroger Tracker par identifiant et
Agent pour la clôture, avec concurrence bornée. Garder les erreurs locales à
chaque lecture. Préserver la persistance et la planification existantes.

## Constitution Check
Avant et après conception, conformité aux §§8.5, 13 et 14.3 de Symphony.
Aucune dépendance nouvelle. GitHub reste dans son adaptateur. Tests Cargo avec
doubles sous profil devenv, tests Node et guide docs/dashboard.md.

## Project Structure
Phase 0 dans research.md. Phase 1 dans data-model.md, contracts/ et quickstart.md.
Code dans src/{agent,main,dashboard,orchestrator}.rs, src/adapters/github/publish.rs
et dashboard/src/filters.js. Intégration dans tests/orchestration.rs.
