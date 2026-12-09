# Plan — Nettoyer les copies terminales au démarrage

**Branche** — `GH-7` | **Date** — 2026-12-09 | **Spécification** — [spec.md](spec.md)

## Résumé

Faire lister les tickets terminaux après la validation du workflow et avant le premier sondage. Réutiliser le nettoyage sécurisé déjà employé par la réconciliation et les relances. Un échec de lecture est signalé et laisse la boucle démarrer.

## Contexte technique

Rust, Tokio, Cargo et l’environnement devenv du projet. Les copies résident sous la racine configurée. L’adaptateur GitHub utilise sa lecture REST paginée existante. Aucune nouvelle dépendance.

## Vérification de la constitution

| Principe | Application |
| --- | --- |
| I | Symphony §8.1, §8.6, §9.5 et §11.1. Les choix de démarrage et le traitement des erreurs sont documentés dans [research.md](research.md). |
| II–III | Rust et tests Cargo. Utiliser l’environnement devenv lorsqu’il est disponible. |
| IV | L’orchestrateur dépend de `Tracker`. Le périmètre GitHub, la pagination et la normalisation restent dans l’adaptateur. |
| V | Des doubles locaux et de vraies copies temporaires vérifient la suppression, la conservation et le démarrage après un échec. La cible HTTP vérifie la lecture paginée et son atomicité. |

La conception conserve les frontières d’intégration et le format du workflow. Ces contrôles s’appliquent après la phase de conception.

## Structure et phases

- `src/tracker.rs` expose la lecture par états utilisée par le démarrage et le sondage.
- `src/adapters/github.rs` réutilise la pagination, les erreurs et la normalisation pour les états demandés.
- `src/orchestrator.rs` attend la liste terminale sous contrôle de l’arrêt, puis réutilise son nettoyage par ticket pour les états terminaux confirmés.
- `tests/orchestration.rs` vérifie le démarrage nominal et dégradé. `tests/github_contract.rs` couvre le contrat de lecture. `src/adapters/github/publish/tests.rs` adapte le double qui compte les sondages de tickets ouverts.

La recherche fixe les choix de démarrage. La conception décrit les [entités](data-model.md), le [contrat GitHub](contracts/github-state-list.md) et les [contrôles](quickstart.md). Les tests précèdent l’implémentation, puis la suite Cargo valide les régressions.
