# Plan GH-4 — Plusieurs tours Codex dans la même session

**Branche** — `meloetta/GH-4` · [Spécification](spec.md)

## Résumé

Faire vivre le processus et le thread Codex pendant une tentative. Avant toute continuation, l’orchestrateur valide le ticket auprès du gestionnaire.

## Contexte technique

Rust, Tokio, Cargo et JSON-RPC sur les flux existants. Faux gestionnaire local et faux app-server pour la validation hors ligne. Aucune dépendance supplémentaire.

## Vérification de la constitution

Les exigences de Symphony sont citées dans la spec. Le protocole Codex reste dans `src/adapters/codex.rs`, l’éligibilité dans `src/orchestrator.rs` et la validation de la configuration dans `src/workflow.rs`. Les tests Cargo couvrent les changements observables. La vérification finale tente devenv. Le plan respecte ces principes après conception.

## Phases et structure

1. [Recherche](research.md) sur la coordination et les conditions d’arrêt.
2. [Modèle](data-model.md), [contrat](contracts/configuration.md) et [guide de validation](quickstart.md).
3. Implémenter les tests avant le code. Étendre l’interface interne `src/agent.rs` pour faire arbitrer la continuation par l’orchestrateur. Conserver les chemins existants de fin, annulation et nettoyage.
