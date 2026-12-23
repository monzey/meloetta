# Implementation Plan: Images des tickets et des revues — GH-126

**Branch**: `GH-126-issue-images` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/GH-126-issue-images/spec.md`

## Summary

Lors de la préparation d’une tentative, les adaptateurs `github` et `github_project` résolvent les images du corps, les valident et les écrivent dans `.meloetta/attachments/`. Le prompt Liquid est alors rendu avec `issue.attachments`. Codex ajoute les raster en `localImage` au premier `turn/start`. `github_review_feedback` fait de même pour les commentaires et fils, dans `.meloetta/review-attachments/`. `.git/info/exclude` ignore `.meloetta/`. Aucune dépendance nouvelle.

## Technical Context

**Language/Version**: Rust edition 2024, toolchain du dépôt

**Primary Dependencies**: `reqwest` et `liquid` déjà présents. Aucune nouvelle crate.

**Storage**: Fichiers du workspace, hors index Git

**Testing**: `cargo test --locked` sur `--lib` et les cibles d’intégration sans socket (`codex_contract`, `workflow`, `orchestration`, `workspace`)

**Target Platform**: Linux, service Meloetta

**Project Type**: Service d’orchestration et adaptateurs

**Performance Goals**: Au plus 8 téléchargements par source, 10 s et 5 Mio chacun, uniquement hors du polling

**Constraints**: Liste blanche d’hôtes, jeton absent des redirections et des URL signées, échec d’image non bloquant, pas de socket dans les nouveaux tests locaux

**Scale/Scope**: Un ticket ou un retour de revue à la fois, 8 images utiles

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Symphony**: §§3.1, 4.1.1, 10.5 et 12 sont cités. `attachments` est une extension hôte, pas un champ exigé du modèle d’ordonnancement. Les choix de plafonds et d’hôtes sont documentés dans la spec.
- **II. Rust**: Module et tests Cargo, sans nouvelle dépendance.
- **III. devenv**: Les tests locaux restent la commande Cargo déjà documentée.
- **IV. Adaptateurs**: L’analyse d’URL, le HTTP et le jeton restent dans l’adaptateur GitHub. L’orchestrateur n’appelle qu’une méthode par défaut du tracker et ne connaît pas les hôtes.
- **V. Validation**: Tests du nominal et des refus (format, URL, redirection, jeton, exclude, Liquid, Codex).

Après conception : les gates restent satisfaits. `PromptRenderer` ne duplique pas de secret dans le prompt. Les URL signées ne sortent pas du téléchargeur.

## Project Structure

### Documentation (this feature)

```text
specs/GH-126-issue-images/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── attachments.md
└── tasks.md
```

### Source Code (repository root)

```text
src/tracker.rs                         # Attachment et méthode par défaut
src/attachments n’est pas à la racine
src/adapters/github/attachments.rs     # extraction, politique, validation, écriture
src/adapters/github.rs                 # REST body_html à la préparation
src/adapters/github/project.rs         # GraphQL bodyHTML à la préparation
src/adapters/github/publish/review.rs  # images du retour de revue
src/workspace.rs                       # .git/info/exclude
src/workflow.rs                        # re-rendu Liquid
src/orchestrator.rs                    # après prepare, avant l’agent
src/adapters/codex.rs                  # localImage au tour 1
src/agent.rs                           # prompt préparé partagé
docs/github-adapter-profile.md
docs/github-project-adapter-profile.md
README.md
WORKFLOW.md
```

## Complexity Tracking

Aucun écart de constitution. Pas de nouvelle dépendance et pas de nouveau réglage de workflow.
