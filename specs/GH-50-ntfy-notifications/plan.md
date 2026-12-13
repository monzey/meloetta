# Plan d’implémentation : Notifications de publication et de revue de PR via ntfy (GH-50)

**Branche** : `meloetta/GH-50` | **Date** : 2026-12-13 | **Spécification** : [spec.md](spec.md)

**Entrée** : Spécification de fonctionnalité dans [spec.md](spec.md)

## Résumé

Ajouter une extension top-level optionnelle `notifications` dans `WORKFLOW.md`, une interface interne découplée `Notifier` + `NotificationEvent` avec file asynchrone bornée et déduplication dans l’orchestrateur, un premier adaptateur `ntfy` s’appuyant sur `reqwest` (`src/adapters/ntfy.rs`), l’exclusion systématique des variables d’environnement de notification dans les hooks workspace et les quatre agents (`codex`, `antigravity`, `grok`, `claude`), ainsi que la documentation et les tests automatisés complets.

## Contexte technique

**Langage / Version** : Rust (édition 2024, chaîne d’outils gérée par `devenv` / Nix)

**Dépendances principales** : `reqwest` 0.12 (déjà présente, rustls-tls), `tokio` 1 (sync/time/rt-multi-thread), `serde` / `yaml_serde`, `tracing` — **zéro nouvelle dépendance**

**Stockage** : État de déduplication uniquement en mémoire dans l’orchestrateur (couche d’observabilité best-effort)

**Tests** : `cargo test --locked` (cibles sans socket localement + cible `ntfy_http_contract` sur socket local exécutée en CI `nix.yml`)

**Plateforme cible** : Linux (local et VPS headless / Nix)

**Type de projet** : Service CLI + bibliothèque Rust (`meloetta`)

**Objectifs de performance** : Envoi de notification strictement asynchrone et non bloquant (coût $O(1)$ dans la boucle d’orchestration), délai configurable (`timeout_ms`, défaut 10 000 ms)

**Contraintes** :
- Découplage strict orchestrateur / fournisseur `ntfy` (Principe IV).
- File bornée (`32` en attente + en vol par défaut) avec abandon immédiat sans attente en cas de saturation.
- Expurgation complète du jeton et de l’URL du topic dans tous les diagnostics et exclusion des variables `$VAR_NAME` des hooks et des 4 agents.

**Portée** : Configuration `WORKFLOW.md`, cœur d’orchestration, adaptateur `ntfy`, câblage `main.rs`, filtrage d’environnement des hooks et agents, documentation et tests.

## Vérification de la constitution

*PORTE : Validée avant la phase 0 et revalidée après la phase 1.*

- **I. Conformité à Symphony** : **CONFORME** — Couvre §3.2 (couche d’observabilité), §5.3 (extension top-level documentée sans toucher à `hooks` §5.3.4), §5.5 (validation), §6.2 (rechargement dynamique avec conservation de la dernière configuration valide), §13.1–§13.2 & §13.7 (avertissements structurés, non-blocage) et §15.3 (résolution `$VAR`, confidentialité et exclusion des sous-processus). Les choix d’implémentation (politique de saturation FIFO + abandon, format des en-têtes/corps `ntfy`, déduplication en mémoire) sont documentés dans [research.md](research.md) et [contracts/notifications.md](contracts/notifications.md).
- **II. Implémentation en Rust** : **CONFORME** — Tout le code et les tests sont en Rust, compilés et exécutés via Cargo.
- **III. Environnement géré par devenv** : **CONFORME** — Aucune nouvelle dépendance système ni outil externe requis.
- **IV. Indépendance des intégrations** : **CONFORME** — L’orchestrateur interagit uniquement avec le trait `Notifier` et le type normalisé `NotificationEvent`. Tous les détails HTTP, en-têtes `Title`/`Click`/`Authorization` et expurgation `reqwest` sont confinés à `src/adapters/ntfy.rs`. L’orchestrateur est testé avec des doubles locaux de `Notifier`.
- **V. Validation des comportements** : **CONFORME** — Chaque comportement observable (validation/reload workflow, émission/déduplication des 5 événements, saturation sans blocage, contrat HTTP `ntfy`, expurgation d’URL/jeton, exclusion des variables dans hooks + 4 agents) est couvert par des tests automatisés.

## Structure du projet

### Documentation (cette fonctionnalité)

```text
specs/GH-50-ntfy-notifications/
├── spec.md                    # Spécification fonctionnelle
├── checklists/
│   └── requirements.md        # Checklist qualité de la spécification
├── plan.md                    # Ce plan d’implémentation
├── research.md                # Décisions d’architecture
├── data-model.md              # Entités, états et transitions
├── quickstart.md              # Guide de validation rapide
├── contracts/
│   └── notifications.md       # Contrat YAML, HTTP ntfy, saturation et secrets
└── tasks.md                   # Liste de tâches (générée par $speckit-tasks)
```

### Code source (racine du dépôt)

```text
src/
├── workflow.rs                      # NotificationKind, NotificationsSettings, NtfySettings, validation et résolution $VAR
├── workspace.rs                     # with_removed_envs pour les hooks workspace
├── orchestrator.rs                  # Intégration de NotificationQueue, émission des 5 transitions, rechargement à chaud
├── orchestrator/
│   └── notifications.rs             # Trait Notifier, NotificationEvent, file bornée asynchrone, déduplication, avertissements
├── adapters/
│   ├── mod.rs                       # Export pub mod ntfy
│   ├── ntfy.rs                      # NtfyNotifier (reqwest POST, Title/Click/Bearer, timeout, expurgation URL/jeton)
│   ├── codex.rs                     # with_removed_env / exclusion des variables de notification
│   ├── antigravity.rs               # with_removed_env / exclusion des variables de notification
│   ├── grok.rs                      # with_removed_env / exclusion des variables de notification
│   └── claude.rs                    # with_removed_env / exclusion des variables de notification
└── main.rs                          # Câblage NtfyNotifier, SecretRedactor et exclusion env dans configure()

tests/
├── workflow.rs                      # Validation schéma notifications, $VAR, défauts, erreurs
├── ntfy_contract.rs                 # Contrat ntfy sans socket (en-têtes, Bearer, corps, expurgation d’erreurs avec URL/jeton)
├── ntfy_http_contract.rs            # Contrat HTTP réel sur socket local (exécuté en CI nix.yml)
├── orchestration.rs                 # Émission, déduplication, rechargement à chaud, saturation sans attente, échecs
├── workspace.rs                     # Exclusion des variables de notification dans les hooks workspace
├── codex_contract.rs                # Exclusion des variables de notification dans codex
├── antigravity_contract.rs          # Exclusion des variables de notification dans antigravity
├── grok_contract.rs                 # Exclusion des variables de notification dans grok
└── claude_contract.rs               # Exclusion des variables de notification dans claude

README.md                            # Documentation utilisateur notifications + exemple ntfy + lien contrat
```

**Décision de structure** : Conserver l’organisation mono-crate existante de Meloetta (`src/workflow.rs`, `src/orchestrator/` + `src/orchestrator.rs`, `src/adapters/`, `tests/`), en plaçant l’interface interne de notification dans un sous-module `src/orchestrator/notifications.rs` réexporté par `src/orchestrator.rs` et l’adaptateur concret dans `src/adapters/ntfy.rs` comme demandé par le ticket.

## Suivi de complexité

Aucune violation de la constitution à justifier.
