# Plan — Reprendre une revue de PR (GH-15)

**Copie** GH-15 | [Spec](spec.md)

## Résumé

Séparer la publication et la remise dans le workflow de Meloetta. Après publication, la CI GitHub valide le SHA de la PR. L’adaptateur confirme la remise et libère le créneau. GitHub porte l’attente et le redémarrage reprend le routage existant.

## Contexte technique

Rust, Tokio, reqwest, Git et Codex app-server existants. Configuration YAML et prompt Liquid dans WORKFLOW.md. Aucun ajout de dépendance ni de stockage local lié à la revue. CI GitHub Actions et Cargo avec devenv, faux app-server et faux GitHub pour la validation.

## Constitution

- I et IV — Symphony §8.2–8.5, §9, §11.5 et §12. Le cœur conserve le routage et reçoit uniquement les événements de cycle de vie. Le dépôt, la branche, les retours et les écritures restent dans l’adaptateur.
- II et III — Code Rust et vérifications Cargo dans devenv quand l’environnement est accessible.
- V — Tests de cycle complet, redémarrage, réconciliation concurrente, échec et rejeu du retrait, CI par SHA et refus de PR hors périmètre.
- Accès — README et contrat décrivent les permissions du jeton hôte. Les champs du ticket et les arguments d’outil ne donnent aucun contrôle sur les destinations.

## Structure et phases

1. **Recherche** — Vérifier les opérations GitHub et la liste des PR fermées. Voir [research.md](research.md).
2. **Conception** — Définir [l’état](data-model.md), [les outils](contracts/github-review.md) et [la validation](quickstart.md).
3. **Remise** — Tests avec les doubles existants, activation dans src/workflow.rs et src/main.rs, opérations dans src/adapters/github/publish/review.rs, protocole dans src/adapters/codex.rs, libération dans src/agent.rs et src/orchestrator.rs.
4. **Révision** — Pagination des retours, validation de la PR avant lecture et publication, même branche et PR entre les tentatives.
5. **Intégration** — WORKFLOW.md, README.md, revue du diff et contrôles Cargo.

La conception respecte les cinq principes après vérification des contrats. Le mode historique de publication seule demeure compatible.
