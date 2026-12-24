# Implementation Plan: Pièces jointes GitHub étendues — GH-132

**Branch**: `GH-132-github-file-attachments` | **Date**: 2026-12-23 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/GH-132-github-file-attachments/spec.md`

## Summary

Étendre `src/adapters/github/attachments.rs` pour reconnaître les assets de release du dépôt, les liens bruts normalisés vers `raw.githubusercontent.com`, les fichiers `user-attachments/files` et les liens Markdown autorisés. Valider PDF (`%PDF-`) et textes UTF-8 sans octet nul, en plus des images. Lire les commentaires d’issue à la préparation d’une tentative, avec le même budget que le corps. Conserver le jeton sur le premier saut authentifié et l’omettre après redirection, y compris vers `objects.githubusercontent.com` et `release-assets.githubusercontent.com`. Codex continue de n’injecter que les raster. Aucune dépendance nouvelle.

## Technical Context

**Language/Version**: Rust edition 2024, toolchain du dépôt

**Primary Dependencies**: `reqwest` déjà présent. Aucune nouvelle crate.

**Storage**: Fichiers du workspace sous `.meloetta/attachments/` et `.meloetta/review-attachments/`, hors index Git

**Testing**: `cargo test --locked --lib --bins` plus les cibles d’intégration sans socket listées par le workflow. Les tests nouveaux restent dans le module `attachments` et dans `codex_contract` / `workflow`. Pas de `github_contract`, pas de `ntfy_http_contract`, pas de `nix build` de tests.

**Target Platform**: Linux, service Meloetta

**Project Type**: Service d’orchestration et adaptateurs

**Performance Goals**: Au plus 8 téléchargements et 16 entrées par source, 10 s et 5 Mio chacun, uniquement hors du polling. Commentaires bornés à 3 pages de 100.

**Constraints**: Liste blanche d’hôtes, jeton absent des redirections et des domaines signés, échec non bloquant, pas de socket dans les tests locaux

**Scale/Scope**: Un ticket ou un retour de revue à la fois

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Symphony**: §§11, 11.5 et 15 sont cités, avec §§3.1, 4.1.1, 10.5 et 12. Les pièces jointes restent hors du modèle d’ordonnancement. Les plafonds, hôtes et le plafond de pages de commentaires sont documentés dans la spec.
- **II. Rust**: Évolution du module existant et tests Cargo, sans nouvelle dépendance.
- **III. devenv**: Les tests locaux restent la commande Cargo du workflow, dans devenv si l’environnement est disponible.
- **IV. Adaptateurs**: L’analyse d’URL, le HTTP et le jeton restent dans l’adaptateur GitHub. L’orchestrateur ne connaît pas les hôtes.
- **V. Validation**: Tests du nominal et des refus (formats, URL, redirection privée sans jeton, commentaires, exclude déjà couvert, Liquid, Codex).

Après conception : les gates restent satisfaits. Le jeton n’est pas recopié dans le prompt, les journaux d’échec ne portent que l’hôte, et les URL signées ne sortent pas du téléchargeur.

## Project Structure

### Documentation (this feature)

```text
specs/GH-132-github-file-attachments/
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
src/adapters/github/attachments.rs     # classification, extraction, validation, budget
src/adapters/github.rs                 # commentaires REST à la préparation
src/adapters/github/project.rs         # même lecture via le client REST du dépôt
src/adapters/codex.rs                  # inchangé : localImage png/jpeg/webp
src/orchestrator.rs                    # libellé du repli prompt
docs/github-adapter-profile.md
docs/github-project-adapter-profile.md
docs/security.md
WORKFLOW.md
README.md                              # puce « En bref » seulement
```

## Complexity Tracking

Aucun écart de constitution. Pas de nouvelle dépendance et pas de nouveau réglage de workflow.

## Post-design Constitution Check

Les décisions de [research.md](./research.md) restent dans l’adaptateur GitHub. Le contrat [contracts/attachments.md](./contracts/attachments.md) reprend les hôtes et l’absence de jeton après redirection. Aucune gate supplémentaire n’est ouverte.
