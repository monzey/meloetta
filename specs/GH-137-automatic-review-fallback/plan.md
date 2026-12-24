# Implementation Plan: Repli du relecteur automatique

**Branch**: `GH-137-automatic-review-fallback` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/GH-137-automatic-review-fallback/spec.md`

## Summary

La revue automatique n’accepte aujourd’hui qu’un agent. Un quota sur cet agent laisse le cycle en attente jusqu’à son reset. Le workflow gagne une liste facultative `github_publish.review.automatic.fallback`, validée comme `agent.fallback` et restreinte aux agents déjà configurés. Pendant une revue, `dispatch` parcourt `AutomaticReviewSettings::preference()` au lieu du seul `policy.agent`, avec les mêmes contrôles de publication et de quota. Voir [recherche](research.md), [modèle](data-model.md), [contrat](contracts/automatic-review-fallback.md) et [validation](quickstart.md).

## Technical Context

**Language/Version**: Rust, édition du dépôt, Tokio.

**Primary Dependencies**: aucune nouvelle. `serde` et `yaml_serde` désérialisent déjà le front matter.

**Storage**: aucun. Les suspensions de quota et le cycle de revue restent en mémoire et dans le fichier de reprise existant.

**Testing**: Cargo. `tests/workflow.rs` pour le schéma. `tests/orchestration.rs` pour la bascule et l’attente, avec doubles locaux.

**Target Platform**: service d’orchestration Linux déjà livré.

**Project Type**: service Rust unique.

**Performance Goals**: le choix parcourt au plus les agents configurés. Pas d’objectif de débit nouveau.

**Constraints**: pas de socket local. Ne pas lancer `github_contract`, `ntfy_http_contract` ni `nix build` avec les tests du paquet. Ne pas modifier le décompte de `max_rounds` ni l’ordre `agent.kind` / `agent.fallback` hors de la revue. Rétrocompatible si `automatic.fallback` est absent.

**Scale/Scope**: `src/workflow.rs`, `src/orchestrator.rs`, `tests/workflow.rs`, `tests/orchestration.rs`, `docs/github-publish.md`, et les littéraux `AutomaticReviewSettings` rendus incomplets par le nouveau champ.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- I. Symphony §8.4 et §11.5. Le quota explicite reste le seul signal de suspension. Le choix d’une préférence de revue distincte de `agent.fallback`, mais incluse dans les agents configurés, est documenté dans [research.md](research.md).
- II–III. Rust et Cargo. Les tests s’exécutent dans devenv quand il est disponible. Aucune dépendance nouvelle.
- IV. La sélection reste dans l’orchestrateur et ne connaît que `AgentKind`, `supports_publication` et le quota. Les tests utilisent `FakeAgent`.
- V. Le nominal (repli libre, tous suspendus, liste absente) et les rejets (inconnu, doublon, agent non configuré, repli sans publication) sont couverts. La borne `max_rounds` est vérifiée par un accord après bascule.

Revue après conception : aucune violation. Aucune nouvelle dépendance.

## Project Structure

### Documentation (this feature)

```text
specs/GH-137-automatic-review-fallback/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/automatic-review-fallback.md
└── tasks.md
```

### Source Code (repository root)

```text
src/workflow.rs
src/orchestrator.rs
tests/workflow.rs
tests/orchestration.rs
docs/github-publish.md
```

Le dépôt est un service Rust unique. Pas de nouveau module.

## Complexity Tracking

Aucune violation de constitution à justifier.
