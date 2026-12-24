# Implementation Plan: Activer la boucle de revue automatique — GH-135

**Branch**: `GH-135-activer-revue-auto` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/GH-135-activer-revue-auto/spec.md`

## Summary

Activer `github_publish.review.automatic` dans le `WORKFLOW.md` du dépôt, sans changer le moteur livré par GH-114. Conserver `status: In Review` et `workflow: nix.yml`. Choisir l’agent `codex`, `max_rounds: 3` et des consignes de revue adaptées à Meloetta. Compléter les sections « Passage en revue » et « Retours de revue » pour `automatic_review_pending` et la reprise après corrections. Couvrir le fichier réel par un test de parse et de rendu dans `tests/workflow.rs`.

## Technical Context

**Language/Version**: Rust edition 2024, toolchain du dépôt. Le changement produit est du Markdown YAML et un test Cargo.

**Primary Dependencies**: Aucune nouvelle dépendance. Parseur de workflow et gabarit Liquid déjà présents.

**Storage**: `WORKFLOW.md` versionné. Le cycle de revue persiste déjà via le fichier de reprise de GH-114.

**Testing**: `cargo test --locked --test workflow`, dans la commande locale sans socket du workflow. Pas de `github_contract`, pas de `ntfy_http_contract`, pas de `nix build` de tests.

**Target Platform**: Linux, service Meloetta

**Project Type**: Configuration de workflow d’un service d’orchestration

**Performance Goals**: Aucun changement de débit. La borne reste 3 tours, déjà appliquée par l’orchestrateur.

**Constraints**: Agent présent dans `agent.kind` ou `agent.fallback`. Consignes non vides. Entier positif. Aucune variable Liquid inconnue. Pas de section de référence ajoutée à `README.md`. Documentation de l’option déjà dans `docs/github-publish.md`.

**Scale/Scope**: Un fichier de workflow et un test de caractérisation. Pas de nouveau comportement moteur.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Symphony**: §§5.2, 5.4, 11.5 et 12 sont cités. La politique et le prompt restent dans `WORKFLOW.md`. Les écritures de suivi restent des outils d’agent. Le choix d’agent, de borne et de consignes est documenté avant mise en œuvre, conformément au contrat déjà décrit dans `docs/github-publish.md`.
- **II. Rust**: Aucun nouveau module. Le test de non-régression est un test Cargo.
- **III. devenv**: La vérification locale est la commande Cargo du workflow, dans devenv si l’environnement est disponible.
- **IV. Adaptateurs**: Aucune règle GitHub nouvelle. Le rôle de relecteur et l’outil `github_handoff` existent déjà.
- **V. Validation**: Le chargement du `WORKFLOW.md` réel et le rendu des deux consignes sont couverts par `tests/workflow.rs`. Les refus (agent inconnu, consigne vide, borne nulle) sont déjà testés.

Après conception : les gates restent satisfaits. Aucune dépendance, aucun secret dans les consignes, `README.md` inchangé.

## Project Structure

### Documentation (this feature)

```text
specs/GH-135-activer-revue-auto/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── workflow.md
└── tasks.md
```

### Source Code (repository root)

```text
WORKFLOW.md                 # front matter automatic + prompt développeur
tests/workflow.rs           # parse et rendu du WORKFLOW.md du dépôt
docs/github-publish.md      # inchangé : le contrat est déjà documenté
```

**Structure Decision**: Un seul projet Rust. Le comportement observable de ce ticket est le contenu de `WORKFLOW.md`. Le test vit à côté des autres caractérisations de ce fichier.

## Complexity Tracking

Aucun écart de constitution. Pas de nouvelle dépendance et pas de nouveau réglage hors du bloc déjà spécifié.
