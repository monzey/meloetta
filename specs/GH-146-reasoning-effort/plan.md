# GH-146 — Effort par agent

## Summary
Vérifier les contrats puis typer le réglage, tester les adaptateurs et la reprise à chaud.

## Technical Context
Rust, Cargo et devenv existants. Réutiliser optional_strict_string et la configuration figée par session.

## Constitution Check
Avant et après conception, les sections 6.2 et 10 de SPEC.md restent respectées.
Aucune dépendance ni permission nouvelle. Les protocoles restent dans les adaptateurs,
avec doubles locaux, tests de rejet et guides thématiques.

## Project Structure
src/workflow.rs valide puis src/adapters/{grok,claude,codex}.rs transmettent.
tests/workflow.rs et les trois contrats vérifient les comportements.
Voir research.md, data-model.md, contracts/agents.md et quickstart.md.
