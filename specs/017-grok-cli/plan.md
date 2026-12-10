# Plan d’implémentation — Adaptateur Grok CLI

**Branche** : `meloetta/GH-43` | **Date** : 2026-12-10 | **Spécification** : [spec.md](spec.md)
**Entrée** : Spécification [specs/017-grok-cli/spec.md](spec.md) et demande GH-43

## Résumé

Intégrer Grok Build CLI (`grok`) comme troisième adaptateur d’agent dans Meloetta (`AgentKind::Grok`), utilisable comme agent principal ou de secours (`agent.fallback`), en mutualisant le canal Unix local de publication/revue GitHub avec Antigravity, en collectant les métriques de tokens et de durée dans les journaux et le tableau de bord Solid, et en couvrant tous les scénarios nominaux et dégradés par des tests automatisés.

## Contexte technique

**Langage / Version** : Rust édition 2024 (service et adaptateurs), JavaScript / SolidJS (tableau de bord `dashboard/`).
**Dépendances principales** : existantes uniquement (`tokio`, `serde`, `serde_json`, `yaml_serde`, `tempfile`, `time`, `libc`, `futures-util`, `tracing`, `axum`, SolidJS/Vite). Aucune nouvelle dépendance structurante.
**Stockage** : mémoire vive (métriques et projection tableau de bord) et marqueur local `.git/meloetta-local-handoff` dans la copie du ticket.
**Tests** : `cargo test --locked` (unitaires + intégration `tests/grok_contract.rs`, `tests/workflow.rs`, `tests/orchestration.rs`, `tests/github_contract.rs`), `npm --prefix dashboard test`, `npm --prefix dashboard run build`, `nix build`.
**Plateforme cible** : Linux (`x86_64-linux`, `aarch64-linux`).
**Contraintes** : exécution sans shell dans un groupe de processus dédié, filtrage strict de l’environnement excluant les jetons GitHub, prompt transmis par fichier temporaire `0600` hors de la copie, compatibilité ascendante des workflows Codex et Antigravity.

## Vérification constitutionnelle

*GATE : vérifié avant la conception et revalidé après la conception.*

- **I. Conformité à Symphony** : PASS — Les sections applicables de [SPEC.md](../../SPEC.md) sont identifiées dans [spec.md](spec.md) et les choix d’implémentation propres à Grok (`--output-format stream-json`, `--prompt-file`, filtrage d’environnement, classification des erreurs/quotas) sont documentés dans [research.md](research.md) et [contracts/grok-adapter.md](contracts/grok-adapter.md).
- **II. Implémentation en Rust** : PASS — L’adaptateur `src/adapters/grok.rs`, le canal mutualisé `src/adapters/publication.rs`, la configuration `src/workflow.rs`, le câblage `src/main.rs` et l’orchestrateur `src/orchestrator.rs` sont écrits en Rust et testés par Cargo.
- **III. Environnement devenv** : PASS — Aucune nouvelle dépendance système ni crate externe requise ; le projet reste compilable et testable dans l’environnement devenv/Nix existant.
- **IV. Indépendance des intégrations** : PASS — Tout le protocole CLI Grok (`stream-json`, drapeaux, diagnostics, quotas) reste confiné à `src/adapters/grok.rs`. Le cœur d’orchestration continue de passer par le trait `Agent` et reste testable avec des doubles locaux.
- **V. Validation des comportements** : PASS — Tous les comportements observables (configuration, exécution, isolation des secrets, prompt file, publication/revue, remise locale, métriques, quota/bascule, annulation, timeout, inactivité, tableau de bord) sont couverts par des tests automatisés.
- **Contraintes techniques** : PASS — Aucune dépendance ajoutée ; les prérequis, la configuration et la politique de permissions headless sont documentés dans `README.md`.

## Structure du projet

### Documentation (cette fonctionnalité)

```text
specs/017-grok-cli/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── checklists/
│   └── requirements.md
├── contracts/
│   └── grok-adapter.md
└── tasks.md
```

### Code source impacté

```text
src/
├── workflow.rs                      # AgentKind::Grok, GrokSettings et validation
├── main.rs                          # Enregistrement Grok dans WorkflowAgents et précontrôle
├── orchestrator.rs                  # stall_timeout_ms Grok, agent_activity, grok_publication_pending
└── adapters/
    ├── mod.rs                       # Module grok, publication mutualisé, resolve_executable partagé
    ├── publication.rs               # Canal Unix local mutualisé (déplacé depuis antigravity/publication.rs)
    ├── antigravity.rs               # Utilisation du canal mutualisé et resolve_executable
    ├── grok.rs                      # Nouvel adaptateur Grok Build CLI
    └── github/publish/tests.rs      # Mise à jour import publication + test reprise publication Grok

dashboard/src/
├── App.jsx                          # Agent Grok, libellé agent_activity neutre, motifs Grok
├── Metrics.jsx                      # Agent Grok dans la ventilation par agent
└── metrics.test.js                  # Tests rendu Grok (métriques, tentatives, bascules, motifs)

tests/
├── grok_contract.rs                 # Contrat complet de l’adaptateur Grok (nominaux, erreurs, quotas, publication)
├── fixtures/
│   ├── fake_grok.sh                 # Faux exécutable Grok pour scénarios de contrat
│   └── fake_grok_publish.sh         # Faux exécutable Grok pour publication via meloetta agent-tool
├── workflow.rs                      # Tests configuration agent.kind / agent.fallback / grok:
├── orchestration.rs                 # Tests stall_timeout_ms, remise locale, métriques et bascule quota Grok
└── github_contract.rs               # Test de bout en bout du canal agent-tool avec Grok

README.md                            # Documentation installation, auth, YAML et permissions headless Grok
```

## Découpage d’exécution

1. **Mutualisation et prérequis** : extraire `src/adapters/publication.rs` depuis `src/adapters/antigravity/publication.rs` (avec libellé d’agent paramétré) et partager `resolve_executable` dans `src/adapters/mod.rs`.
2. **Configuration et câblage** : ajouter `AgentKind::Grok` et `GrokSettings` dans `src/workflow.rs`, enregistrer `Grok` dans `WorkflowAgents` et `configure` (`src/main.rs`), et raccorder `stall_timeout_ms`, `agent_activity` et `grok_publication_pending` dans `src/orchestrator.rs`.
3. **Adaptateur Grok** : implémenter `src/adapters/grok.rs` (précontrôle exécutable, prompt file `0600` hors copie, lancement direct dans un groupe de processus avec env filtré, `--no-memory`, `--output-format stream-json`, `--cwd`, options `model`/`permission_mode`/`sandbox`, parsing NDJSON + `stderr`, extraction tokens et reset quota, canal publication/revue et remise locale).
4. **Tableau de bord et documentation** : ajouter `Grok` et ses codes de motifs dans `dashboard/src/App.jsx` et `dashboard/src/Metrics.jsx`, recompiler le bundle Solid, et documenter Grok dans `README.md`.
5. **Tests et vérifications finales** : ajouter `tests/grok_contract.rs`, les fixtures `fake_grok.sh` / `fake_grok_publish.sh`, étendre `tests/workflow.rs`, `tests/orchestration.rs`, `tests/github_contract.rs`, `src/adapters/github/publish/tests.rs`, `src/main.rs` et `dashboard/src/metrics.test.js`, puis exécuter `cargo test --locked`, `npm --prefix dashboard test`, `npm --prefix dashboard run build` et `nix build`.

## Suivi de complexité

Aucune dérogation à la constitution.
