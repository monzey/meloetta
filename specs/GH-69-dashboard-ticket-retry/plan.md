# Plan d’implémentation : Relance ciblée d’un ticket depuis le tableau de bord (GH-69)

**Branch**: `GH-69-dashboard-ticket-retry` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)

**Input**: Spécification de fonctionnalité `/specs/GH-69-dashboard-ticket-retry/spec.md`

## Summary

Ajouter une commande opérateur de relance ciblée `POST /api/v1/{issue_identifier}/retry` sur le serveur HTTP local du tableau de bord (`127.0.0.1` uniquement, protégé same-origin), reliée à la boucle unique de `Orchestrator` par un canal borné de commandes. L’orchestrateur lève les échecs définitifs bloqués, avance les relances planifiées ou retire de façon sûre le marqueur `.git/meloetta-local-handoff`, journalise `event = "operator_retry_requested"`, publie l’état mis à jour et déclenche une réconciliation/relance immédiate au cycle suivant en respectant toutes les règles d’éligibilité, dépendances `blocked_by`, quotas et limites de concurrence. Côté SolidJS (`dashboard/src/TicketDetail.jsx`), afficher un bouton **Relancer** uniquement pour les tickets relançables avec un retour clair (en cours, succès, erreur API) sans bloquer le flux SSE, puis documenter la fonctionnalité dans `README.md`.

## Technical Context

**Language/Version**: Rust (édition 2024, Cargo verrouillé) pour le service d’orchestration et l’API HTTP ; JavaScript / SolidJS 1.9 + Vite 8 (Node 22) pour le tableau de bord embarqué.

**Primary Dependencies**: Dépendances existantes uniquement — `axum`, `tokio`, `serde`, `serde_json`, `reqwest` (parsing URL same-origin), `time`, `tracing`, `solid-js`, `vite`. Aucune nouvelle dépendance ajoutée.

**Storage**: État en mémoire dans `Orchestrator` + fichier de reprise `.meloetta-recovery-*.json` existant + marqueur de remise locale `.git/meloetta-local-handoff` sur le système de fichiers de la copie de travail.

**Testing**: `cargo test --locked` (cibles sans socket local en local, suite complète en CI `nix.yml`) + `npm --prefix dashboard test` (`node:test` avec Solid SSR).

**Target Platform**: Linux (`x86_64-linux`, `aarch64-linux`), serveur HTTP local lié exclusivement à `127.0.0.1`.

**Project Type**: Service d’orchestration Rust + application web SolidJS compilée et embarquée dans le binaire.

**Performance Goals**: Réponse HTTP `POST /retry` rapide et non bloquante vis-à-vis du flux SSE ; aucune requête réseau GitHub exécutée de manière synchrone dans le gestionnaire HTTP.

**Constraints**: Aucune interruption des autres tentatives actives ni perte des métriques/historiques en mémoire ; protection same-origin / anti-DNS-rebinding ; manipulation sûre du marqueur `.git/meloetta-local-handoff` (vérification de propriétaire, refus des liens symboliques).

**Scale/Scope**: Modifications ciblées sur `src/workspace.rs`, `src/orchestrator.rs`, `src/dashboard.rs`, `dashboard/src/{live.js,labels.js,TicketDetail.jsx,App.jsx,style.css}`, tests unitaires/d’intégration Rust et frontend, et `README.md`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Conformité à Symphony**: PASS — Couvre SPEC §7.1/§7.3/§7.4 (autorité unique et idempotence), §8.2–§8.4 (éligibilité, concurrence, relances), §13.7 (endpoint opérationnel `POST`, enveloppe d’erreur JSON, `405`), §14.4 (intervention opérateur sans redémarrage) et §15.1–§15.2 (frontière locale et sûreté filesystem). Les choix d’implémentation (politique same-origin, champ `retryable`, option `clear_local_handoff`) sont documentés dans `research.md` et `contracts/retry-api.md`.
- **II. Implémentation en Rust**: PASS — Toute la logique d’orchestration, de vérification filesystem et d’API HTTP est écrite en Rust et compilée/testée via Cargo.
- **III. Environnement géré par devenv**: PASS — Aucun outil externe supplémentaire ; utilise les outils Rust et Node 22 déjà fournis par `devenv.nix`.
- **IV. Indépendance des intégrations**: PASS — La relance opérateur passe par les traits internes `Tracker` et `Agent` existants ; tous les cas sont testables avec `FakeTracker` / `FakeAgent` et `tower::ServiceExt::oneshot` sans appel réseau ni socket local.
- **V. Validation des comportements**: PASS — Chaque scénario nominal et chaque cas d’échec/garde-fou (orchestrateur, HTTP, filesystem, frontend) est couvert par un test automatisé déterministe.
- **Contraintes techniques**: PASS — Aucune nouvelle dépendance ajoutée.

*Post-Phase 1 re-check*: PASS — Le modèle de données, le contrat HTTP et les transitions d’état respectent intégralement les cinq principes constitutionnels.

## Project Structure

### Documentation (this feature)

```text
specs/GH-69-dashboard-ticket-retry/
├── plan.md              # Plan technique
├── research.md          # Décisions de conception et sécurité
├── data-model.md        # Entités et transitions d’état
├── quickstart.md        # Guide de validation reproductible
├── contracts/
│   └── retry-api.md     # Contrat HTTP et UI de relance opérateur
└── tasks.md             # Liste des tâches ordonnées ($speckit-tasks)
```

### Source Code (repository root)

```text
src/
├── workspace.rs         # Suppression sûre de .git/meloetta-local-handoff (clear_local_handoff)
├── orchestrator.rs      # Canal de commandes opérateur, suivi blocked/handed_off/local_handoffs, relance immédiate
└── dashboard.rs         # Route POST /api/v1/{identifier}/retry, garde same-origin, champ retryable dans IssueDetail

dashboard/
└── src/
    ├── live.js          # Client retryIssue() non bloquant pour le flux SSE
    ├── labels.js        # Libellé et motif operator_retry_requested
    ├── TicketDetail.jsx # Bouton Relancer conditionnel, états de retour, helper isRetryable/retryErrorMessage
    ├── App.jsx          # Gestion d’état de la relance par ticket sélectionné
    ├── style.css        # Styles accessibles du bouton Relancer et des messages de retour
    ├── detail.test.js   # Tests SSR + interactions de relance
    └── live.test.js     # Tests client HTTP retryIssue

tests/
├── workspace.rs         # Tests unitaires clear_local_handoff (nominal, absent, symlink, mauvais propriétaire)
└── orchestration.rs     # Tests bout-en-bout orchestrateur + router HTTP /retry (404, 409, 403, 202, concurrence, quotas, blocked_by, local_handoff)

README.md                # Documentation utilisateur de la relance depuis le tableau de bord et l’API locale
```

**Structure Decision**: Conserver l’organisation mono-dépôt existante (`src/`, `dashboard/src/`, `tests/`), sans nouveau module ni nouvelle crate.

## Complexity Tracking

Aucune dérogation constitutionnelle.
