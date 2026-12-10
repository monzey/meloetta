# Plan — Suivre la CI des PR (GH-32)

**Branche** `meloetta/GH-32`
**Spécification** [spec.md](spec.md)

## Résumé

Le service conserve une publication vérifiée dans la file de relance et consulte GitHub après la sortie de l’agent. L’adaptateur de publication réutilise ses contrôles de CI et de remise pour l’outil d’agent et le suivi autonome. Le tableau de bord projette les observations produites par les deux chemins.

## Contexte technique

Rust, Tokio et Cargo côté service. L’adaptateur GitHub garde son client HTTP et son accès de publication. Le tableau de bord conserve les routes JSON et SSE existantes et affiche le lien du run. Aucune nouvelle dépendance. Les tests injectent un tracker, un agent et des réponses GitHub locaux. Les tests du tableau de bord utilisent les outils JavaScript déjà configurés.

Le premier contrôle attend le maximum entre 30 secondes et le délai de reprise configuré pour la tentative. Après une lecture valide en attente, le délai est de 30 secondes. Après une erreur, le délai est le maximum entre 30 secondes et le backoff existant calculé sur le nombre d’erreurs consécutives. Le client de publication respecte les en-têtes de temporisation GitHub. Un échec définitif entre dans le backoff normal des reprises d’agent.

## Vérification de la constitution

Les exigences Symphony sont identifiées dans la spécification. Le cœur possède les décisions de réservation et de relance. Les appels et vérifications propres à GitHub restent côté adaptateur. Les tests couvrent les transitions et leurs échecs. Cargo et le tableau de bord sont vérifiés dans devenv quand ses entrées sont disponibles. La configuration et les permissions existantes sont documentées dans le README.

## Phase 0 — Recherche

[Décisions de conception](research.md).

## Phase 1 — Conception

- [Modèle de suivi](data-model.md)
- [Contrat de projection et de reprise](contracts/ci-follow-up.md)
- [Guide de vérification](quickstart.md)

| Zone | Fichiers |
| --- | --- |
| Réservation, intervalles et reprise | `src/orchestrator.rs`, `src/agent.rs`, `src/main.rs`, `src/workflow.rs` |
| Publication, suivi, validation et limites GitHub | `src/adapters/github.rs`, `src/adapters/github/publish.rs`, `src/adapters/github/publish/review.rs`, `src/adapters/github/publish/session.rs` |
| Tableau de bord et documentation | `src/dashboard.rs`, `dashboard/src/App.svelte`, `README.md`, `WORKFLOW.md` |
| Tests | `tests/orchestration.rs`, `src/adapters/github/publish/tests.rs` |

La conception conserve les frontières d’intégration et le modèle de reprise sans base durable, conformément aux principes I à V.
