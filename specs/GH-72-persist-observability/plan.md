# Plan — Persistance de l’observabilité

**Spécification** [GH-72](spec.md)

## Contexte technique

Rust 2024, Cargo, Tokio et Axum. Réutiliser serde, serde_json, tempfile et
sha2. Les données restent sous `workspace.root` sur le système de fichiers
local. Le rendu HTTP reprend la projection et le contrat existants.

## Vérification de la constitution

| Principe | Application |
| --- | --- |
| I. Symphony | Le stockage d’observabilité est facultatif et indépendant de la reprise §8.4. Documenter le choix en §13.5 et §18.2. |
| II. Rust | Implémentation et tests Cargo en Rust. |
| III. devenv | Vérifier dans devenv quand accessible, avec les cibles locales sans socket imposées par GH-72. |
| IV. Intégrations | La projection utilise les tickets et observations normalisés. Les tests injectent un tracker et un agent locaux. |
| V. Validation | Vérifier les cumuls, les résultats, le changement de périmètre, la confidentialité et les erreurs par des tests automatisés. |

## Phase 0 — Choix

Voir [recherche](research.md).

## Phase 1 — Conception

- `src/orchestrator/observability.rs` gère le fichier dédié, la version, le
  périmètre, la durée et les erreurs. Partager la primitive atomique avec
  `src/orchestrator/recovery.rs`, avec des chemins et schémas indépendants.
- `src/dashboard.rs` produit et réhydrate une projection persistable explicite
  et ordonnée, sans envoyer les données d’activité ou de diagnostic au stockage.
- `src/orchestrator.rs` restaure l’état au démarrage et le sauvegarde aux
  transitions, dont l’arrêt. La collecte est active avec ou sans HTTP. Un
  rechargement qui change le dépôt rétablit les cumuls de ce dépôt et ignore
  les événements d’observabilité tardifs du dépôt précédent.
- `tests/orchestration.rs` couvre l’intégration via le routeur en mémoire.
  Les modules Rust couvrent la projection, les permissions et le remplacement.
- [Modèle](data-model.md), [contrat](contracts/dashboard.md) et
  [validation](quickstart.md).

La conception satisfait les cinq principes sans nouvelle dépendance.
