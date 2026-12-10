# Implementation Plan: Exécuter les hooks du cycle de vie des workspaces

**Branch**: `GH-6` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/019-workspace-lifecycle-hooks/spec.md`

## Summary

Ajouter le support complet des hooks du cycle de vie des workspaces (`hooks.after_create`, `hooks.before_run`, `hooks.after_run`, `hooks.before_remove` et `hooks.timeout_ms` avec défaut à 60 s) dans la configuration `WORKFLOW.md`, le gestionnaire de workspaces `Workspaces` et l’orchestrateur `Orchestrator`, avec exécution POSIX isolée par groupe de processus, temporisation stricte, journalisation structurée avec troncature de sortie, rechargement à chaud et couverture de tests complète.

## Technical Context

**Language/Version**: Rust (édition 2024, Cargo 1.99)

**Primary Dependencies**: `tokio` (`process`, `time`, `sync`, `io-util`), `serde`, `yaml_serde`, `tracing`, `libc`, `tempfile` — aucune nouvelle dépendance ajoutée.

**Storage**: Système de fichiers local pour les copies de travail (`<workspace.root>/<workspace_key>`).

**Testing**: `cargo test` (tests unitaires et tests d’intégration `workflow`, `workspace`, `orchestration` avec doubles locaux et vrais répertoires temporaires).

**Target Platform**: Linux (POSIX avec `bash` et `git` fournis par `package.nix` et `devenv`).

**Project Type**: Service CLI et bibliothèque Rust (`src/lib.rs`, `src/main.rs`).

**Performance Goals**: Aucun blocage de la boucle d’orchestration pendant l’exécution d’un hook ; interruption réactive d’un hook dépassant `hooks.timeout_ms` ou annulé.

**Constraints**: Confinement strict sous `workspace.root` sans liens symboliques, vérification de propriété avant exécution/suppression, exclusion des jetons GitHub du service de l’environnement enfant, troncature des sorties dans les journaux structurés.

**Scale/Scope**: Quatre points d’exécution de hooks par cycle de vie de workspace dans un orchestrateur mono-créneau.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principe | Vérification pré-conception | Vérification post-conception |
| --- | --- | --- |
| I. Conformité à Symphony | Couvre SPEC.md §5.3.4, §6.2, §6.4, §9.2, §9.4, §15.3–15.4, §16.5, §17.2 et §18.1. | Tous les choix laissés à l’implémentation (shell `bash --noprofile --norc -lc`, suppression du répertoire partiel sur échec `after_create`, relance `Transient`, troncature 512 car.) sont documentés dans [research.md](research.md) et [contracts/workspace-hooks.md](contracts/workspace-hooks.md). |
| II. Implémentation en Rust | Implémentation exclusivement en Rust, compilée et testée par Cargo. | Conforme, aucune nouvelle dépendance externe. |
| III. Environnement devenv | Utilise la chaîne Rust, `bash` et `git` fournis par le dépôt / `devenv`. | Conforme, aucun outil système supplémentaire requis. |
| IV. Indépendance des intégrations | Les hooks restent dans la couche configuration/workspace/orchestration ; les adaptateurs tracker/agents ne sont pas couplés aux hooks. | Conforme ; `Orchestrator` ne transmet que le nom de la variable de secret tracker issue de `workflow.settings` pour l’isolation d’environnement. |
| V. Validation des comportements | Tests prévus pour les cas nominaux, échecs, timeouts, annulations, réutilisation, nettoyage et rechargement à chaud selon SPEC.md §17.2. | Conforme ; plan de tests détaillé dans [quickstart.md](quickstart.md). |

Aucune violation de la constitution.

## Project Structure

### Documentation (this feature)

```text
specs/019-workspace-lifecycle-hooks/
├── plan.md                        # Ce plan d’implémentation
├── research.md                    # Décisions techniques et alternatives
├── data-model.md                  # Entités, règles de validation et transitions
├── quickstart.md                  # Commandes et scénarios de validation
├── checklists/
│   └── requirements.md            # Contrôle qualité de la spécification
├── contracts/
│   └── workspace-hooks.md         # Contrat YAML, exécution, erreurs et journaux
└── tasks.md                       # Liste de tâches générée par $speckit-tasks
```

### Source Code (repository root)

```text
src/
├── adapters/
│   └── mod.rs                     # Exposer `pub(crate) async fn terminate` pour réutilisation
├── workflow.rs                    # Ajouter `HooksSettings`, défaut 60 s et validation dans `Workflow::parse`
├── workspace.rs                   # Exécution bornée des 4 hooks, nettoyage asynchrone, journalisation structurée
├── orchestrator.rs                # Câbler `before_run`, `after_run`, `cleanup` async et rechargement à chaud des hooks
└── main.rs                        # Passer `config.hooks` et `tracker_secret` à `Workspaces`

tests/
├── workflow.rs                    # Tests parsing/défauts/validation de `hooks` et `hooks.timeout_ms`
├── workspace.rs                   # Tests directs des 4 hooks, timeout, groupe de processus, sécurité et journaux
└── orchestration.rs               # Tests bout-en-bout blocage (`after_create`/`before_run`), continuation (`after_run`/`before_remove`) et reload

README.md                          # Documentation concise de la section `hooks` dans `WORKFLOW.md`
```

**Structure Decision**: Conserver l’architecture plate existante du crate Rust (`src/workflow.rs`, `src/workspace.rs`, `src/orchestrator.rs`, `src/main.rs`) sans introduire de nouvelle crate ni de couche superflue. L’exécution des hooks appartient au gestionnaire de workspaces (`src/workspace.rs`), conformément à Symphony §3.1 (« Workspace Manager: Runs workspace lifecycle hooks »).

## Complexity Tracking

Aucune violation de constitution à justifier.
