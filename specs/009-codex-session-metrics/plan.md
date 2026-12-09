# Plan — Suivre les métriques des sessions Codex

**Branche** — `GH-11`
**Date** — 2026-12-09
**Spécification** — [spec.md](spec.md)

## Résumé

Extraire la télémétrie absolue dans l’adaptateur Codex, puis agréger les écarts de tokens, la durée et les limites dans l’orchestrateur. Exposer ces valeurs lors des mises à jour et des fins de tentative dans les journaux JSON.

## Contexte technique

- Rust et Cargo, avec l’environnement versionné dans `devenv.nix`.
- Tokio pour le canal des événements et l’horloge monotone, serde_json pour le protocole et tracing pour les journaux. Les dépendances existantes suffisent.
- État en mémoire avec trois compteurs par tentative active et un agrégat pour la vie du service. Le coût par mise à jour est constant, hors lecture et journalisation de la limite reçue.
- Tests avec un app-server simulé, un agent simulé et une horloge contrôlée.

## Contrôle de la constitution

Les principes I à V sont satisfaits avant et après conception. La spécification cite Symphony. Le [dossier de conception](research.md) documente ses choix avant mise en œuvre. Rust, Cargo et devenv restent le cadre de développement. Le cœur reçoit des compteurs indépendants du protocole et une limite opaque. Les événements simulés et les journaux capturés permettent de vérifier chaque comportement.

## Structure et phases

1. **Recherche** — Confirmer les formes du protocole et fixer les conventions dans [research.md](research.md).
2. **Conception** — Décrire les compteurs dans [data-model.md](data-model.md), le format visible dans [le contrat des journaux](contracts/session-metrics.md) et la validation dans [quickstart.md](quickstart.md).
3. **Implémentation** — Étendre `src/agent.rs` et `src/adapters/codex.rs` pour normaliser les notifications reçues. Agréger et journaliser dans `src/orchestrator.rs` à partir de la clé de la tentative. Tester le protocole avec `tests/codex_contract.rs` et `tests/fixtures/fake_app_server.sh`. Tester le cycle de vie simulé dans `tests/orchestration.rs`. Référencer le contrat depuis `README.md`.
