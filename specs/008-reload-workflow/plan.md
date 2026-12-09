# Plan — Recharger le workflow (GH-5)

**Branche** — `GH-5` | **Spécification** — [spec.md](spec.md)

## Résumé

Faire relire `WORKFLOW.md` à l’orchestrateur, puis appliquer le workflow et ses intégrations ensemble après validation. La boucle continue de traiter les sessions en cours avec la dernière version valide pendant une erreur.

## Contexte technique

Rust, Tokio, Cargo et l’environnement devenv du projet. Les interfaces internes `Tracker` et `Agent` restent les points d’intégration de l’orchestrateur. Aucune nouvelle dépendance. Le sondage du chemin existant détecte aussi un fichier remplacé par renommage. La prévalidation aux échéances de relance et avant les opérations de session réutilise la même lecture.

## Vérification de la constitution

| Principe | Application |
| --- | --- |
| I | Symphony §6.2–6.3, §11.5 et §17.1. Les décisions de rechargement et la portée des sessions sont documentées dans [research.md](research.md). |
| II–III | Rust et tests Cargo dans l’environnement devenv quand il est accessible. |
| IV | La construction des intégrations appartient au point d’entrée. L’orchestrateur accepte des doubles locaux. |
| V | Tests automatisés des versions valides, des erreurs, du démarrage, de la réconciliation et du rétablissement. |

La conception conserve les frontières d’intégration et le format du workflow. Ces contrôles s’appliquent après la phase de conception.

## Structure et phases

- `src/workflow.rs` sépare la lecture du chemin de l’analyse et de la résolution d’un contenu lu.
- `src/main.rs` assemble et valide les intégrations et la configuration de la copie lors du démarrage et des changements.
- `src/orchestrator.rs` conserve le dernier ensemble validé, actualise la cadence, garde les échéances et vérifie l’autorisation de dispatch avant le sondage et les relances. Les sessions conservent le contexte nécessaire à leur suivi et à leur nettoyage.
- `tests/orchestration.rs` exerce le rechargement en boucle avec de vrais fichiers, une horloge contrôlée et des doubles locaux. `src/main.rs` couvre la validation du point d’entrée.

La phase de recherche documente la détection et la portée des réglages. La conception décrit les [états](data-model.md), le [contrat opérateur](contracts/workflow-reload.md) et les [contrôles](quickstart.md). Les tests précèdent l’implémentation, puis la suite Cargo valide les régressions.
