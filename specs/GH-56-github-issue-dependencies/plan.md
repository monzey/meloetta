# Plan — Dépendances d’issues GitHub (GH-56)

**Branche** `meloetta/GH-56` · **Spécification** [spec.md](spec.md)

## Résumé et contexte technique

Enrichir les tickets GitHub au chargement et à l’actualisation, uniquement pour les issues actives portant les labels de routage. Lire toutes les pages avant de calculer `dispatchable`. Réutiliser les champs `Ticket` et la sérialisation Liquid. Rust, Reqwest, Tokio et Cargo dans devenv restent la pile utilisée, sans nouvelle dépendance ni persistance.

## Vérification de la constitution

| Principe | Application |
| --- | --- |
| I · Symphony | Exigences référencées dans la spec, décisions de compatibilité décrites avant implémentation. |
| II · Rust | Adaptation et tests Rust avec Cargo. |
| III · devenv | Vérifications depuis devenv lorsqu’il est disponible. |
| IV · Indépendance | Sémantique des dépendances dans l’adaptateur. Le cœur continue d’appliquer `dispatchable`, avec un contexte de routage générique fourni à chaque lecture. |
| V · Validation | Contrats HTTP, réconciliation via double local et rendu du prompt testés. |

## Structure et phases

- Phase 0 — Vérifier l’API officielle, sa pagination, les erreurs, le rechargement et les règles Symphony. Consigner les décisions dans [research.md](research.md).
- Phase 1 — Décrire le [modèle](data-model.md), le [contrat HTTP et Liquid](contracts/github-dependencies.md) et les [scénarios de validation](quickstart.md).
- Implémentation — Ajouter les tests dans `tests/github_contract.rs` et `tests/orchestration.rs`. Enrichir les lectures dans `src/adapters/github.rs`, transmettre le routage effectif via `src/tracker.rs`, `src/workflow.rs` et `src/orchestrator.rs` en réutilisant le client et son état de quota après une modification des labels. Décrire les usages et erreurs dans `README.md`.

La conception conserve les frontières d’intégration après les phases 0 et 1. Les appels supplémentaires sont limités aux issues actives routées et utilisent le limiteur existant. Les issues terminales restent accessibles au nettoyage, quelle que soit leur liste de labels.
