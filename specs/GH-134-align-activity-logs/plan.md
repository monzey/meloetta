# Implementation Plan: Journaux d’activité alignés

**Branch**: `GH-134-align-activity-logs` | **Date**: 2026-12-24 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/GH-134-align-activity-logs/spec.md`

## Summary

La chronologie du tableau de bord fragmente la réflexion Grok, duplique le message de fin de tour et dédouble toute action qui passe d’en cours à terminé ou en échec. La projection commune dans `Issue::push_activity` absorbe ces transitions sur la dernière ligne. Grok accumule les deltas de réflexion et retient le dernier message d’assistant pour le compte rendu. Claude et Antigravity ne republient pas un message de résultat identique au message déjà émis.

## Technical Context

**Language/Version**: Rust (édition du crate Meloetta, toolchain devenv)

**Primary Dependencies**: Aucune nouvelle dépendance. `serde_json` et les types `ActivityStep` existants.

**Storage**: Mémoire de session uniquement. La chronologie et le compte rendu ne sont pas persistés (comportement actuel).

**Testing**: `cargo test --locked` ciblé : `--lib` (`dashboard`) et `--test grok_contract --test claude_contract --test antigravity_contract --test codex_contract`. Pas de `github_contract` ni `ntfy_http_contract`.

**Target Platform**: Service d’orchestration Linux local.

**Project Type**: Binaire et bibliothèque Rust, tableau de bord HTTP déjà en place.

**Performance Goals**: Une mise à jour de chronologie reste un accès à la dernière étape. Le texte de réflexion Grok est borné avant émission.

**Constraints**: Tampon de 50 étapes (`MAX_ACTIVITY_STEPS`). Résumé d’activité de 200 caractères (`MAX_ACTIVITY_SUMMARY_CHARS`). Compte rendu de 2 000 caractères (`MAX_TURN_SUMMARY_CHARS`). Assainissement et masquage des secrets inchangés. Aucun socket ouvert par les tests de ce ticket.

**Scale/Scope**: Quatre adaptateurs (`grok`, `codex`, `claude`, `antigravity`) et la projection `dashboard`. Pas de changement d’API HTTP ni d’interface Solid.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Symphony** : le changement reste dans §§ 13.4, 13.6 et 13.7. Les résumés ne pilotent pas l’orchestration. PASS.
- **II. Rust** : modifications confinées au crate existant. PASS.
- **III. devenv** : les tests s’exécutent avec la toolchain déjà décrite. PASS.
- **IV. Indépendance des intégrations** : la projection commune ne connaît pas le protocole natif. Chaque adaptateur normalise avant d’émettre `ActivityStep`. PASS.
- **V. Validation** : chaque comportement observable est couvert par un test de tableau de bord ou de contrat d’adaptateur. PASS.
- **Documentation** : `docs/dashboard.md` décrit les règles de regroupement. `docs/cli-agents.md` renvoie à ce comportement pour Grok. `README.md` n’est pas étendu. PASS.
- **Dépendances** : aucune dépendance nouvelle. PASS.

## Project Structure

### Documentation (this feature)

```text
specs/GH-134-align-activity-logs/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/activity.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
src/dashboard.rs                         # push_activity : transition, réflexion, message
src/adapters/grok.rs                     # deltas thinking, dernier message assistant
src/adapters/claude.rs                   # statuts assistant, doublon de résultat
src/adapters/antigravity.rs              # doublon DONE / result
src/adapters/codex.rs                    # aucun changement de protocole si les libellés sont déjà stables
tests/grok_contract.rs
tests/claude_contract.rs
tests/antigravity_contract.rs
tests/codex_contract.rs
tests/fixtures/fake_grok.sh
tests/fixtures/fake_claude.sh
tests/fixtures/fake_antigravity.sh
tests/fixtures/fake_app_server.sh
docs/dashboard.md
docs/cli-agents.md
```

**Structure Decision**: Un seul crate. La règle de chronologie vit dans `src/dashboard.rs`. Les adaptateurs n’émettent que des étapes déjà normalisées. `fold_activity` expose la même règle aux tests de contrat.

## Post-design Constitution Check

Les artefacts de phase 1 ne déplacent aucune règle hors de l’adaptateur concerné et n’ajoutent pas de dépendance. Le gate reste PASS.
