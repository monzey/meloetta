# Plan — Alignement de WORKFLOW.md et CodexSettings sur Symphony §5.3 et §5.3.6 (GH-82)

**Branche** `meloetta/GH-82` · **Date** 2026-12-11 · [Spécification](spec.md)

## Résumé et contexte technique

- **Langage / Outils** : Rust (édition 2024), Tokio, Serde (`serde`, `serde_json`, `yaml_serde`), Cargo, devenv.
- **Dépendances** : Aucune nouvelle dépendance ajoutée ; réutilisation de `serde`, `serde_json`, `yaml_serde` et `std::collections::BTreeMap`.
- **Approche technique** :
  1. **Compatibilité ascendante (`src/workflow.rs`)** : retirer `#[serde(deny_unknown_fields)]` de `Settings` afin d’ignorer les clés top-level inconnues (`SPEC.md` §5.3) et de `Provider` tout en ajoutant `#[serde(flatten)] pub extra: BTreeMap<String, serde_json::Value>` pour préserver les clés additionnelles de `tracker.provider` côté cœur (`SPEC.md` §5.3.1). Conserver `#[serde(deny_unknown_fields)]` et toute la validation existante sur les sections configurées par Meloetta ainsi que sur `repository` et `token`.
  2. **Politiques Codex pass-through (`src/workflow.rs`, `src/adapters/codex.rs`)** : ajouter `approval_policy: Option<serde_json::Value>`, `thread_sandbox: Option<String>` et `turn_sandbox_policy: Option<serde_json::Value>` à `CodexSettings` (`None` par défaut). Valider leur forme de base au parsing (compatible avec `codex app-server generate-json-schema`, sans figer une énumération fermée). Dans `src/adapters/codex.rs`, appliquer ces valeurs dans `thread/start` (`approvalPolicy`, `sandbox`) et `turn/start` (`approvalPolicy`, `sandboxPolicy`) lorsqu’elles sont renseignées, et conserver strictement les défauts durcis historiques (`"never"`, `"workspace-write"`, `workspaceWrite` avec `<cwd>`, `<cwd>/.git` si `github_publish` actif, `networkAccess: false`, `excludeSlashTmp: true`, `excludeTmpdirEnvVar: true`) lorsqu’elles sont omises. Le mécanisme existant de rechargement à chaud (`Orchestrator::reload_workflow` + `configure`) reconstruit `Codex` avec les nouveaux réglages pour les tentatives suivantes tout en conservant la dernière configuration valide en cas d’erreur.
  3. **Tests automatisés (`tests/workflow.rs`, `tests/codex_contract.rs`, `tests/fixtures/fake_app_server.sh`)** : couvrir les clés inconnues top-level et `tracker.provider`, le rejet des champs invalides dans les sections connues, les défauts durcis Codex (avec et sans `github_publish`), les surcharges valides/invalides et le rechargement à chaud.
  4. **Documentation (`README.md`, `SPEC.md`)** : documenter les options Codex pass-through, leurs défauts durcis, la compatibilité ascendante et les restrictions volontaires conservées pour le profil Meloetta (front matter requis, `workspace.root` requis, `workspace.source` requis, `tracker.required_labels` non vide selon §15.5).

## Vérification de la constitution

- **I. Conformité à Symphony** : Les exigences Symphony (§5.2, §5.3, §5.3.1, §5.3.3, §5.3.6, §6.2–6.4, §10.5, §15.5, §17.1, §17.5) sont explicitement identifiées ; les défauts durcis et restrictions volontaires du profil Meloetta sont documentés dans les artefacts de conception, `README.md` et `SPEC.md`.
- **II. Implémentation en Rust** : Toutes les modifications de production et de tests contractuels sont en Rust et exécutées via Cargo.
- **III. Environnement devenv** : Aucune nouvelle dépendance ; la chaîne Rust/Cargo fournie par devenv suffit.
- **IV. Indépendance des intégrations** : La préservation des clés additionnelles de `tracker.provider` reste générique côté cœur (`BTreeMap<String, serde_json::Value>`), la validation GitHub reste confinée au profil GitHub, et les politiques Codex restent confinées à `CodexSettings` et `src/adapters/codex.rs`. Tous les tests utilisent des doubles locaux sans socket.
- **V. Validation des comportements** : Tous les comportements observables (parsing, validation, préservation `tracker.provider`, défauts Codex, surcharges Codex, publication avec politique par défaut, rechargement à chaud valide et invalide) sont couverts par des tests automatisés dans `tests/workflow.rs` et `tests/codex_contract.rs`.

## Structure du projet

### Documentation (cette fonctionnalité)

```text
specs/GH-82-workflow-codex-alignment/
├── spec.md                       # Spécification fonctionnelle
├── plan.md                       # Ce plan d’implémentation
├── research.md                   # Décisions techniques et vérification du schéma Codex
├── data-model.md                 # Modèle de données et règles de validation
├── contracts/
│   └── workflow-codex.md         # Contrat YAML et protocole Codex app-server
├── quickstart.md                 # Guide de validation locale sans socket
└── tasks.md                      # Liste ordonnée des tâches ($speckit-tasks)
```

### Code source concerné

| Zone | Fichiers |
| --- | --- |
| Chargeur et validation `WORKFLOW.md` | `src/workflow.rs` |
| Adaptateur protocole Codex | `src/adapters/codex.rs` |
| Tests unitaires et contractuels | `tests/workflow.rs`, `tests/codex_contract.rs`, `tests/fixtures/fake_app_server.sh` |
| Documentation | `README.md`, `SPEC.md` |

## Re-vérification post-conception

La conception respecte intégralement les principes I à V de la constitution. Aucune nouvelle dépendance ni nouvelle permission externe n’est introduite ; aucune dérogation de complexité n’est nécessaire.
