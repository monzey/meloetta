# Implementation Plan: Adaptateur tracker GitHub Projects

**Branch**: `023-github-project-tracker` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/023-github-project-tracker/spec.md`

## Summary

Ajouter un second adaptateur de tracker `github_project` (GitHub Projects v2) en coexistence avec l’adaptateur historique `github` (GitHub Issues), conformément à Symphony (§4.1–4.2, §5.3.1, §10.5, §11.1–11.5, §15). L’approche découple la validation de configuration et l’instanciation du tracker par `tracker.kind`, implémente un client GraphQL `GitHubProject` (avec pagination par curseur, filtrage mono-dépôt par workflow, mapping `Status`/`Priority` et réutilisation de la lecture REST des dépendances `blocked_by`), et étend `Publisher` pour effectuer la remise en revue (`review.status`) et le blocage définitif (`blocked.status`) par mutation GraphQL de la colonne `Status` du tableau.

## Technical Context

**Language/Version**: Rust (édition 2024, compilateur fourni par `devenv`)

**Primary Dependencies**: `reqwest` (`json`, `rustls-tls`), `serde`, `serde_json`, `yaml_serde`, `tokio`, `time`, `tracing` — **aucune nouvelle dépendance Cargo**.

**Storage**: Fichiers JSON atomiques existants sous `workspace.root` (`.meloetta-recovery-*.json`, `.meloetta-observability-*.json`) ; aucun changement de format requis grâce à `tracker.scope()` canonique et `Ticket.native_ref`.

**Testing**: `cargo test --locked` (tests unitaires et d’intégration dans `devenv` avec doubles locaux HTTP `tokio::net::TcpListener` et faux `Tracker`).

**Target Platform**: Linux (`x86_64-linux`, `aarch64-linux`, binaire statique musl et paquet Nix).

**Project Type**: Service daemon CLI Rust + tableau de bord HTTP/SSE embarqué.

**Performance Goals**: Lecture paginée par lots de 100 items, rafraîchissement ciblé en 1 requête GraphQL `node(id: ...)` par ticket actif, lecture des dépendances `blocked_by` limitée aux seules issues actives ouvertes satisfaisant `required_labels`.

**Constraints**: Zéro régression sur les workflows `kind: github` existants ; aucune exposition de secret aux agents ou hooks ; requêtes HTTP sérialisées par client avec timeout 10 s et respect strict des limites de débit primaires et secondaires.

**Scale/Scope**: Tableaux GitHub Projects v2 d’utilisateur ou d’organisation multi-dépôts, filtrés par dépôt cible côté workflow, compatibles avec le mode multi-workflows et les plafonds `max_concurrent_agents_by_state`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Conformité à Symphony** : **PASS** — La spec identifie explicitement les sections Symphony couvertes (`§1, §4.1–4.2, §5.3.1, §6.2, §8.1–8.6, §10.5, §11.1–11.5, §15 et §17.4`) et le contrat documente les choix d’implémentation (profil d’adaptateur, normalisation, erreurs §11.4).
- **II. Implémentation en Rust** : **PASS** — Implémentation 100 % Rust compilée et testée via Cargo, sans dépendance externe (`gh`) ni nouvelle crate.
- **III. Environnement de développement géré par devenv** : **PASS** — Aucun changement de toolchain requis ; tous les tests tournent dans `devenv` via `cargo test --locked`.
- **IV. Indépendance des intégrations** : **PASS** — Le plan *renforce* ce principe en retirant de `src/workflow.rs` et `src/main.rs` les hypothèses codées en dur sur `github` / `open` / `closed` / `tracker.scope() == repository`, et en confinant GraphQL et les mutations de projet dans `src/adapters/github/`. L’orchestrateur reste générique sur `Tracker` et testable avec des doubles locaux.
- **V. Validation des comportements** : **PASS** — Chaque exigence (FR-001 à FR-016) et cas limite est associé à un scénario de test automatisé (doubles HTTP locaux + faux tracker), détaillé dans [quickstart.md](quickstart.md).
- **Contraintes techniques & documentation** : **PASS** — Aucune nouvelle dépendance ; un profil documentaire dédié `docs/github-project-adapter-profile.md` sera publié et `README.md` / `SPEC.md` (notes de profil) seront mis à jour dans le même changement.

*Post-Phase 1 re-check* : **PASS** — Le modèle de données ([data-model.md](data-model.md)) et le contrat ([contracts/github-project-adapter.md](contracts/github-project-adapter.md)) ne créent aucune violation de la constitution ni aucun couplage de l’orchestrateur aux types GraphQL.

## Project Structure

### Documentation (this feature)

```text
specs/023-github-project-tracker/
├── plan.md                                  # Ce fichier
├── research.md                              # Phase 0 : décisions techniques & alternatives
├── data-model.md                            # Phase 1 : entités, config, transitions
├── quickstart.md                            # Phase 1 : guide de validation
├── contracts/
│   └── github-project-adapter.md            # Phase 1 : contrat WORKFLOW.md, GraphQL, erreurs
└── checklists/
    └── requirements.md                      # Validation qualité de la spec
```

### Source Code (repository root)

```text
src/
├── tracker.rs                               # Inchangé (Ticket, Routing, Tracker déjà compatibles)
├── workflow.rs                              # Découplage TrackerKind / TrackerProvider / review.status / blocked.status
├── main.rs                                  # Enum WorkflowTracker (GitHub | GitHubProject) & instanciation
├── orchestrator.rs                          # Ajustements mineurs (messages d'erreur de rechargement, issue_repository vs scope)
└── adapters/
    ├── mod.rs                               # Exposition de WorkflowTracker / github_project
    └── github/
        ├── project.rs                       # Nouvel adaptateur GitHubProject (GraphQL items, refresh, priority, deps REST)
        ├── publish.rs                       # Helper ticket_issue_id(ticket) via native_ref, config transition projet
        └── publish/
            ├── review.rs                    # Handoff via review.status (mutation GraphQL) ou review.label selon tracker
            └── blocked.rs                   # Signalement via blocked.status (mutation GraphQL) ou blocked.label + comment

docs/
├── github-adapter-profile.md                # Mise à jour mineure (mention de github_project)
└── github-project-adapter-profile.md        # Nouveau profil documentaire (Symphony §11.2)

README.md                                    # Documentation d’usage GitHub Projects & permissions
```

**Structure Decision**: Conserver la structure mono-crate Rust existante (`src/adapters/github/`). Placer le nouvel adaptateur dans `src/adapters/github/project.rs` permet de réutiliser proprement les helpers privés existants de `src/adapters/github.rs` (`http_client`, `rate_limit_delay`, normalisation des dépendances REST `Dependency`) sans dupliquer la logique HTTP/quotas ni exposer d’internes GitHub au cœur d’orchestration.

## Architecture & Change Breakdown

1. **Découplage de la configuration (`src/workflow.rs`)** :
   - Introduire `TrackerKind` (`GitHub`, `GitHubProject`), `OwnerType` (`User`, `Organization`) et `TrackerProvider` (désérialisé et validé selon `tracker.kind`, tout en préservant les clés supplémentaires dans `extra`).
   - Séparer `tracker.scope()` (identité de coordination/persistance : `owner/repo` pour `github`, `github_project:<owner>/<number>/<repo>` pour `github_project`) de `tracker.issue_repository()` (`owner/repo`, utilisé par `github_publish` et les opérations sur l’issue).
   - Étendre `GitHubReviewSettings` (`label: Option<String>`, `status: Option<String>`, `workflow: String`) et `GitHubBlockedSettings` (`label: Option<String>`, `status: Option<String>`, `comment: bool`) avec validation croisée stricte selon `tracker.kind` (Q3 : exclusivement `label` sur `github`, exclusivement `status` sur `github_project`).
2. **Client `GitHubProject` (`src/adapters/github/project.rs`)** :
   - Implémenter `Tracker` pour `GitHubProject` (lecture GraphQL paginée par curseur, résolution `organization`/`user`, filtrage dépôt/archivage/type `Issue`, mapping `Status` et `Priority` avec surcharge optionnelle, `refresh` via `node(id: ...)`, `issue_by_identifier`, lecture REST `blocked_by` partagée avec `GitHub`).
   - Gérer les quotas primaires et secondaires GraphQL (`429`, `Retry-After`, `X-RateLimit-*`, erreurs `RATE_LIMITED` / messages de limite secondaire) et les diagnostics Symphony §11.4.
3. **Dispatch `WorkflowTracker` (`src/main.rs`)** :
   - Introduire `WorkflowTracker` implémentant `Tracker` et remplacer `Orchestrator<GitHub, WorkflowAgents>` par `Orchestrator<WorkflowTracker, WorkflowAgents>` afin que les workflows `github` et `github_project` puissent coexister dans la même instance multi-workflows.
4. **Publication, revue et blocage (`src/adapters/github/publish*.rs`)** :
   - Ajouter `ticket_issue_id(ticket)` lisant `native_ref["issue_id"]` avec repli sur `ticket.id` pour corriger les vérifications dans `review.rs:699` et `blocked.rs:32`.
   - Ajouter la transition GraphQL `updateProjectV2ItemFieldValue` dans `Publisher` (résolution de l’`optionId` sur le champ `Status` courant, vérification d’idempotence si déjà dans la colonne cible) pour `github_handoff` (`review.status`) et `report_blocked` (`blocked.status`).
5. **Documentation & Tests** :
   - Écrire les tests unitaires et d’intégration couvrant tous les scénarios de [quickstart.md](quickstart.md).
   - Publier `docs/github-project-adapter-profile.md` et mettre à jour `README.md`.

## Complexity Tracking

Aucune violation de la constitution à justifier : zéro nouvelle dépendance, aucun nouveau service/crate, et réduction nette du couplage dans le cœur de configuration.
