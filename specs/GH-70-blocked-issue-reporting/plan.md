# Plan — Signaler les blocages définitifs sur le ticket GitHub (GH-70)

**Branche** `meloetta/GH-70` · [Spécification](spec.md)

## Résumé et contexte technique

Rust, Tokio, Reqwest, Serde, Tracing, Cargo et devenv. La section optionnelle `github_publish.blocked` (`label`, `comment`) est ajoutée au schéma `WORKFLOW.md`, validée au chargement et au rechargement à chaud sans perturber le suivi de revue existant. L’orchestrateur capture le dernier extrait sanitisé de chaque tentative et, sur tout passage en blocage définitif (`Outcome::Permanent` ou blocage orchestrateur irrécupérable), appelle une méthode interne `Agent::report_blocked` uniquement si `github_publish.blocked` est actif. Les erreurs sont journalisées en `warn` (`event = "blocked_report_failed"`) sans interrompre l’orchestration. L’adaptateur GitHub (`Publisher`) vérifie l’issue ouverte, pose le label configuré s’il est absent (en conservant le label de routage, tandis que l’éligibilité exclut tout ticket portant déjà `blocked.label`), et publie le cas échéant un commentaire français synthétique, sanitisé et dédupliqué par marqueur HTML.

## Vérification de la constitution

- **I. Conformité à Symphony** : Les sections Symphony (§5.3, §5.5, §6.2, §7.1–7.4, §8.2, §11.4–11.5, §13.1, §14.1–14.2, §15.3, §17.1, §17.3–17.4) et les choix d’implémentation (conservation du label de routage + exclusion d’éligibilité, marqueur de déduplication) sont documentés avant codage.
- **II. Implémentation en Rust** : Toutes les évolutions sont en Rust pur, compilées et testées avec Cargo.
- **III. Environnement devenv** : Aucune nouvelle dépendance crate ni outil système supplémentaire ; `devenv` existant suffit.
- **IV. Indépendance des intégrations** : L’orchestrateur passe uniquement par `Agent::report_blocked` et `BlockedReport` (`src/agent.rs`). Les appels REST GitHub, le formatage des commentaires et la déduplication sont confinés dans `src/adapters/github/publish/blocked.rs`. Les tests d’orchestration et unitaires utilisent des doubles locaux sans socket.
- **V. Validation des comportements** : Chaque comportement observable (configuration, validation, rechargement à chaud, éligibilité, pose de label, commentaire dédupliqué, sanitisation/secrets, tolérance aux erreurs API, contrat HTTP) est couvert par des tests automatisés dans `workflow`, `orchestration`, `src/adapters/github/publish/tests.rs` et `github_contract`.

## Phases de conception

- [Recherche](research.md) — politique label de routage, interface interne, sanitisation, déduplication et rechargement à chaud.
- [Modèle de données](data-model.md) — `GitHubBlockedSettings`, `BlockedReport`, transitions d’orchestration.
- [Contrat observable](contracts/blocked-reporting.md) — schéma YAML, endpoints HTTP, format de commentaire et journaux.
- [Guide de validation](quickstart.md) — contrôles locaux sans socket et contrat HTTP en CI.

## Fichiers concernés

| Zone | Fichiers |
| --- | --- |
| Configuration, validation et éligibilité | `src/workflow.rs`, `tests/workflow.rs` |
| Interface interne et sanitisation d’extrait | `src/agent.rs` |
| Orchestration, rechargement et tolérance aux pannes | `src/orchestrator.rs`, `src/orchestrator/recovery.rs`, `tests/orchestration.rs` |
| Adaptateur GitHub et contrat HTTP | `src/adapters/github/publish.rs`, `src/adapters/github/publish/blocked.rs`, `src/adapters/github/publish/review.rs`, `src/adapters/github/publish/tests.rs`, `tests/github_contract.rs` |
| Branchement CLI/hôte | `src/main.rs` |
| Documentation utilisateur | `README.md` |

## Re-vérification post-conception

La conception respecte intégralement les principes I à V de la constitution. Aucune nouvelle dépendance n’est introduite ; seule la permission GitHub `Issues: Read and write` sur `MELOETTA_GITHUB_PUBLISH_TOKEN` est documentée dans `README.md`.
