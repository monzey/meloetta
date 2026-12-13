# Tâches GH-78 — Stabiliser les tests de contrat d’agents

Voir la [spécification](spec.md), le [plan](plan.md) et le [guide de validation](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier les cibles locales, l’environnement de test et les exclusions de fichiers générés dans `WORKFLOW.md`, `devenv.nix` et `.gitignore`.

## Phase 2 — Audit des préparations

- [X] T002 Confirmer les préparations à corriger et documenter le choix de classification à partir de `tests/codex_contract.rs`, `tests/claude_contract.rs`, `tests/orchestration.rs`, `tests/workspace.rs`, `tests/github_contract.rs`, `src/adapters/antigravity.rs` et `src/adapters/grok.rs` dans `specs/GH-78-stabiliser-contrats-etxtbsy/research.md` (FR-003).

## Phase 3 — US1 — Obtenir un résultat fiable avec des tests parallèles

**Test indépendant** — Lancer les deux cibles à répétition sous Linux avec plusieurs threads et vérifier leurs assertions existantes.

- [X] T003 [P] [US1] Lier les fixtures versionnées sous les noms avec espace dans `tests/antigravity_contract.rs` et `tests/grok_contract.rs` (FR-001, FR-002).
- [X] T004 [P] [US1] Lier les fixtures de publication dans `tests/github_contract.rs` (FR-002, FR-003).
- [X] T005 [P] [US1] Utiliser un hook versionné dans `tests/fixtures/mark_hook_run.sh` et le lier dans le test existant de `tests/workspace.rs` (FR-003).

## Phase 4 — Validation

- [X] T006 Exécuter la suite locale autorisée et 20 passages parallèles d’Antigravity et Grok décrits dans `specs/GH-78-stabiliser-contrats-etxtbsy/quickstart.md` (FR-001, FR-002, SC-001, SC-002).
- [X] T007 Relire le diff contre `specs/GH-78-stabiliser-contrats-etxtbsy/spec.md` et vérifier la présence de la suite Cargo complète dans `.github/workflows/nix.yml` (FR-003, SC-002).

## Dépendances

T001 et T002 précèdent l’usage des fixtures. T003, T004 et T005 portent sur des fichiers distincts et peuvent avancer indépendamment. T006 et T007 valident l’ensemble. Le périmètre minimal livrable est US1 avec les autres préparations identifiées par l’audit et les contrôles correspondants.
