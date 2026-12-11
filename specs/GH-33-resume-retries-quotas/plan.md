# Plan — Reprendre les relances et délais de quota après redémarrage

**Branche** — `meloetta/GH-33` · **Date** — 2026-12-11 · [Spécification](spec.md)

## Résumé

L’orchestrateur enregistre ses relances, les tentatives en cours sous une forme reprenable et les délais de quota. Avant le premier cycle, il charge les quotas et confirme les tickets auprès du tracker courant. Les délais restaurés rejoignent la file ordinaire.

## Contexte technique

Rust 2024 sous Linux, Tokio pour les échéances en mémoire, JSON versionné avec Serde et remplacement atomique via `tempfile`. Le fichier est privé et stocké sous la racine des copies. Les dates UTC restent interprétables après un redémarrage. Les tests Cargo utilisent des doubles du tracker et de l’agent et les copies Git réelles des fixtures. Aucune nouvelle dépendance.

## Contrôle de la constitution

Les règles Symphony visées figurent dans la spécification. L’interface du tracker délègue à son adaptateur la validation locale d’une référence de reprise. Les agents gardent leur interface existante. Les vérifications utilisent Cargo dans devenv quand ses entrées sont accessibles. Les scénarios nominaux et les échecs de réconciliation font l’objet de tests automatisés. Les [choix](research.md) et le [contrat de reprise](contracts/recovery.md) documentent la politique d’exploitation. Contrôle confirmé après conception.

## Structure et phases

- Préparer les artefacts et vérifier les outils du dépôt.
- Décrire le [modèle](data-model.md), le format et les transitions dans `src/orchestrator/recovery.rs`. Utiliser le stockage validé par `src/workspace.rs`.
- Brancher les écritures sur les transitions dans `src/orchestrator.rs` et les diagnostics dans le tableau de bord. Valider chaque comportement dans `tests/orchestration.rs`.
- Lors de l’intégration de GH-56, transmettre le routage courant à l’adaptateur dès la revalidation initiale et à l’échéance. Le cœur applique l’éligibilité calculée par le tracker, y compris pour un ticket devenu bloqué par une dépendance.
- Documenter l’exploitation dans `README.md` et la politique Symphony dans `SPEC.md`. Exécuter la sélection Cargo du [guide de validation](quickstart.md) et confier la suite complète à `nix.yml`.
