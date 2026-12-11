# Plan d’implémentation : Conformité API HTTP Symphony §13.7.2 (`POST /api/v1/refresh` et `rate_limits`) (GH-81)

**Branch**: `GH-81-http-api-refresh-rate-limits` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Spécification de fonctionnalité `/specs/GH-81-http-api-refresh-rate-limits/spec.md`

## Summary

Compléter la conformité de l’API HTTP locale (`/api/v1/*`) de Meloetta vis-à-vis de `SPEC.md` §13.3 et §13.7.2 sans rompre aucun champ ni comportement consommé par le tableau de bord SolidJS :

1. Ajouter la route `POST /api/v1/refresh` dans `src/dashboard.rs`, protégée par `verify_same_origin`, validant un corps vide ou `{}` (limite 1 024 octets), renvoyant `405 Method Not Allowed` (avec `Allow: POST` et enveloppe JSON) sur les autres méthodes et `503 Service Unavailable` si le canal orchestrateur est indisponible.
2. Étendre `OperatorCommand` avec `Refresh(RefreshGuard)` et un drapeau atomique `Arc<AtomicBool>` de coalescing dans `DashboardState` afin de répondre immédiatement `202 Accepted` (`queued`, `coalesced`, `requested_at`, `operations: ["poll", "reconcile"]`) et d’exécuter un seul cycle immédiat `reload_workflow` + `poll` (incluant `stop_stalled` + `refresh_running` + sondage/dispatch) dans `Orchestrator::run` pour les demandes concurrentes ou rapprochées.
3. Exposer `"rate_limits"` dans `GET /api/v1/state` et `GET /api/v1/events` (`null` initialement, puis dernier instantané `self.metrics.rate_limits` assaini récursivement contre les en-têtes/clés sensibles et motifs secrets selon `SPEC.md` §15.3).
4. Exposer `"session_id"` (`string | null`) et `"state"` (`string`) sur chaque entrée `running` de `GET /api/v1/state`, `GET /api/v1/events` et `GET /api/v1/{issue_identifier}`.
5. Couvrir l’ensemble par des tests unitaires et d’intégration déterministes (`src/dashboard.rs` et `tests/orchestration.rs`), vérifier la non-régression SolidJS (`npm --prefix dashboard test`), et mettre à jour le contrat du tableau de bord sous `specs/` ainsi que `README.md`.

## Technical Context

**Language/Version**: Rust (édition 2024, Cargo verrouillé) pour le service d’orchestration et l’API HTTP locale ; JavaScript / SolidJS 1.9 + Vite 8 (Node 22) pour le tableau de bord embarqué (vérification de rétrocompatibilité uniquement).

**Primary Dependencies**: Dépendances existantes uniquement — `axum`, `tokio`, `serde`, `serde_json`, `reqwest`, `time`, `tracing`, `tower` (tests). Aucune nouvelle dépendance ajoutée.

**Storage**: État en mémoire dans `Orchestrator` (`self.metrics.rate_limits`, `self.running`) et projection immuable `watch::Sender<Arc<Projection>>` dans `Dashboard`. Aucune persistance disque supplémentaire.

**Testing**: `cargo test --locked` sur les cibles sans socket local en local (`--lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace`), `npm --prefix dashboard test`, et suite complète en CI (`nix.yml`).

**Target Platform**: Linux (`x86_64-linux`, `aarch64-linux`), serveur HTTP local lié exclusivement à `127.0.0.1`.

**Project Type**: Service d’orchestration Rust avec serveur HTTP local embarquant le tableau de bord SolidJS.

**Performance Goals**: `POST /api/v1/refresh` répond immédiatement `202 Accepted` sans bloquer sur les appels réseau du tracker ni perturber le flux SSE ; les rafales concurrentes sont fusionnées en O(1) via un verrou atomique sans saturation du canal de commandes.

**Constraints**: Zéro régression sur les champs existants de `/api/v1/state`, `/api/v1/events`, `/api/v1/{identifier}` et `/api/v1/{identifier}/retry` ; aucune fuite de jeton, secret ou en-tête sensible dans `rate_limits` (`SPEC.md` §15.3) ; aucun socket local requis dans les tests ajoutés.

**Scale/Scope**: Modifications ciblées dans `src/agent.rs` (visibilité `pub(crate)` de `redact_secrets`), `src/dashboard.rs`, `src/orchestrator.rs`, `tests/orchestration.rs`, contrats sous `specs/` et `README.md`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Conformité à Symphony**: PASS — Couvre explicitement `SPEC.md` §13.3, §13.5, §13.7.2, §15.3, §17.6 et §18.2. Les choix laissés à l’implémentation (politique same-origin sur `POST /api/v1/refresh`, stratégie de coalescing via garde RAII, règles d’assainissement récursif de `rate_limits`, format exact de `state` et `session_id`) sont documentés dans `research.md` et `contracts/http-api.md` avant implémentation.
- **II. Implémentation en Rust**: PASS — Toutes les modifications du service et de l’API HTTP sont écrites en Rust et testées via Cargo.
- **III. Environnement géré par devenv**: PASS — Aucun outil externe supplémentaire ; utilise les toolchains Rust et Node déjà gérées par `devenv.nix`.
- **IV. Indépendance des intégrations**: PASS — `POST /api/v1/refresh`, `rate_limits`, `session_id` et `state` s’appuient exclusivement sur les traits internes `Tracker` et `Agent` et sont testés avec `FakeTracker` / `FakeAgent` et `tower::ServiceExt::oneshot` sans socket ni réseau.
- **V. Validation des comportements**: PASS — Scénarios nominaux et cas d’échec (`202`, coalescing, `403`, `405`, `400`, `503`, `rate_limits` initial/mis à jour/assaini, `session_id` `null` puis actif, `state` initial puis rafraîchi) sont tous couverts par des tests automatisés déterministes.
- **Contraintes techniques**: PASS — Aucune nouvelle dépendance structurante ajoutée.

*Post-Phase 1 re-check*: PASS — `research.md`, `data-model.md`, `contracts/http-api.md` et `quickstart.md` respectent intégralement la constitution.

## Project Structure

### Documentation (this feature)

```text
specs/GH-81-http-api-refresh-rate-limits/
├── spec.md              # Spécification fonctionnelle
├── checklists/
│   └── requirements.md  # Liste de contrôle qualité de la spécification
├── plan.md              # Plan technique
├── research.md          # Décisions d’architecture et sécurité
├── data-model.md        # Entités, projections et transitions
├── quickstart.md        # Scénarios de validation reproductibles
├── contracts/
│   └── http-api.md      # Contrat HTTP v1 conforme Symphony §13.7.2
└── tasks.md             # Tâches ordonnées ($speckit-tasks)
```

### Source Code (repository root)

```text
src/
├── agent.rs             # Exposer redact_secrets en pub(crate) pour l’assainissement partagé
├── dashboard.rs         # Route POST /api/v1/refresh + coalescing RAII + rate_limits assaini + Active.{session_id, state} + tests unitaires
└── orchestrator.rs      # Traitement OperatorCommand::Refresh dans run() + propagation rate_limits, session_id et state dans publish_dashboard()

tests/
└── orchestration.rs     # Tests d’intégration : réveil immédiat poll+reconcile, coalescing, rate_limits assaini, session_id et state

specs/018-dashboard-activity-git-detail/contracts/dashboard.md  # Mise à jour du contrat principal du tableau de bord
README.md                                                       # Documentation de POST /api/v1/refresh, rate_limits, session_id et state
```

**Structure Decision**: Conserver l’architecture mono-dépôt existante (`src/`, `tests/`, `specs/`, `README.md`) sans introduire de nouveau module ni de nouvelle dépendance.

## Complexity Tracking

Aucune dérogation constitutionnelle.
