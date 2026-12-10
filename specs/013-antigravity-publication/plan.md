# Plan — Publication GitHub depuis Antigravity

**Branche** — `meloetta/GH-29` · [Spécification](spec.md)

## Résumé et contexte technique

Rust, Tokio et les dépendances existantes suffisent. Le workflow active le même `Publisher` pour les deux agents. Codex garde ses outils dynamiques. Antigravity garde son échange headless NDJSON et reçoit une commande locale pour les opérations de publication et de revue. Un socket Unix privé dure le temps de la tentative. La commande relaie une requête bornée et lit le résultat, pendant que Meloetta exécute l’opération avec le ticket et la copie déjà associés.

## Vérification de la constitution

| Principe | Vérification |
| --- | --- |
| I | La spec identifie les sections Symphony. Le contrat documente les accès, l’activation et le traitement des refus. |
| II et III | Service en Rust, tests Cargo et utilisation de devenv lorsqu’il est disponible. |
| IV | Le transport Antigravity et les appels GitHub restent dans les adaptateurs. Le cœur consomme les mêmes événements et résultats de remise qu’avec Codex. |
| V | Faux CLI, API GitHub simulée, Git local et tests de transport couvrent la demande, le rejeu, la CI, les refus et l’isolation des accès. |
| Contraintes | Aucune nouvelle dépendance. Préconditions et permissions dans README et le contrat. |

## Structure et phases

1. [Recherche](research.md), [modèle](data-model.md), [contrat](contracts/command.md) et [validation](quickstart.md).
2. Couvrir les demandes avec le faux éditeur de commandes Antigravity et le double de publication existant.
3. Partager l’état et le dispatch des outils entre `src/adapters/codex.rs` et `src/adapters/antigravity.rs` dans `src/adapters/github/publish/`. Ajouter le transport et la commande locale. Activer le même publisher au démarrage et au rechargement dans `src/main.rs` et enlever le refus dans `src/workflow.rs`. Afficher les motifs de publication dans `dashboard/src/App.svelte`.
4. Documenter les permissions locales et vérifier le diff, les tests et la correspondance avec les critères de réussite.
