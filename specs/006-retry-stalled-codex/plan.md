# Plan de détection et de relance des sessions Codex inactives

**Branche Git** — `main` · **Date** — 2026-12-09 · **Spécification** — [GH-8](spec.md)

## Résumé

Charger le seuil signé depuis le workflow, signaler chaque message Codex décodé à l’orchestrateur et
contrôler l’inactivité pendant le cycle de réconciliation. Demander l’arrêt via le canal existant.
Traiter la confirmation de fin avant de libérer le créneau et d’appliquer le délai de relance.

## Contexte technique

Service Rust, édition 2024, sous Linux. Réutiliser Tokio pour l’horloge monotone, les canaux et les tests
à temps simulé. Le suivi reste en mémoire et utilise le créneau unique du MVP. Les tests Cargo utilisent
un faux agent, un faux gestionnaire de tickets et un serveur Codex local simulé.

## Vérification de la constitution

| Principe | Vérification avant et après conception |
| --- | --- |
| I. Conformité à Symphony | Le périmètre couvre §5.3.6, §6, §8.4–8.5 et §10.6. Les décisions locales figurent dans [research.md](research.md). |
| II. Rust | La configuration, la surveillance et les tests utilisent Rust et Cargo. |
| III. devenv | Tenter les vérifications dans l’environnement versionné. Documenter les restrictions d’environnement et les commandes de repli. |
| IV. Indépendance | L’adaptateur décode le protocole. L’orchestrateur applique le délai et le cycle de vie à partir des événements de l’interface interne. |
| V. Validation | Vérifier le contrat de configuration et d’activité, le délai initial, son report, les valeurs non positives, la fin effective et la relance selon §17.4. |

La conception satisfait les cinq principes et réutilise les dépendances existantes.

## Structure et phases

- Phase 0 — [Décisions](research.md).
- Phase 1 — [Modèle](data-model.md), [contrat](contracts/configuration.md) et [recette](quickstart.md).
- Phase 2 — [Tâches](tasks.md).

| Fichier | Responsabilité |
| --- | --- |
| `src/workflow.rs` | Charger le réglage signé avec sa valeur par défaut. |
| `src/agent.rs` | Définir l’événement interne d’activité corrélé à la tentative. |
| `src/adapters/codex.rs` | Émettre l’activité au décodage des messages, préserver l’issue d’une publication confirmée et attendre la fin du processus. |
| `src/orchestrator.rs` | Suivre l’activité, contrôler le seuil à chaque cycle, conserver le créneau pendant l’arrêt et relancer par le chemin réservé aux échecs transitoires. |
| `tests/workflow.rs`, `tests/codex_contract.rs`, `tests/orchestration.rs` | Vérifier la configuration, le contrat d’activité et les transitions de l’orchestrateur. |
| `src/adapters/github/publish/tests.rs` | Vérifier qu’un arrêt après confirmation conserve le passage en revue. |
| `WORKFLOW.md` | Montrer le réglage dans la configuration du service. |
