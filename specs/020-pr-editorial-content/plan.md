# Plan — Contenu éditorial des demandes de revue

**Copie** GH-46 · **Date** 2026-12-10 · [Spécification](spec.md)

## Résumé

Faire évoluer le schéma et la validation de l’outil partagé. Composer la description avec l’enveloppe existante, ajouter le titre aux champs éditoriaux modifiables et définir la rédaction dans le workflow du dépôt.

## Contexte technique

Rust (édition 2024), Cargo, Serde et client HTTP existants. La PR GitHub demeure le seul stockage du titre et de la description. Les tests de l’adaptateur utilisent les dépôts Git de test et le double GitHub existants. Les tests Cargo du projet s’exécutent sous Linux avec devenv lorsque l’environnement est accessible.

## Conformité à la constitution

| Principe | Vérification avant et après conception |
| --- | --- |
| I | La [spec](spec.md) cite Symphony. Le modèle et le workflow portent la politique éditoriale. Le [contrat](contracts/github-publish.md) explicite les choix locaux. |
| II et III | L’adaptateur reste en Rust. Cargo et l’environnement devenv existants sont utilisés. |
| IV | Les opérations et le schéma restent dans l’adaptateur GitHub partagé. Aucune nouvelle dépendance. |
| V | Les tests couvrent création, reprise, refus avant effets de bord, titre seul et suivi du SHA. |

## Phase 0 — Choix

[Recherche et décisions](research.md) sur les bornes, la mise à jour et l’enveloppe existante.

## Phase 1 — Conception

- [Modèle de données](data-model.md) et [contrat de publication](contracts/github-publish.md).
- [Vérifications reproductibles](quickstart.md).

## Fichiers concernés

- `src/adapters/github/publish.rs` et `src/adapters/github/publish/tests.rs`.
- `.github/PULL_REQUEST_TEMPLATE.md`, `WORKFLOW.md` et `README.md`.
- `tests/workflow.rs` pour contrôler les consignes dans le prompt rendu.
- `specs/004-publish-pull-request/contracts/github-publish.md` et le répertoire Spec Kit de GH-46.
