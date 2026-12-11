# Plan — Reprendre une PR en conflit (GH-42)

**Branche de publication** `meloetta/GH-42`

**Spécification** [spec.md](spec.md)

## Résumé et contexte technique

Rust, Tokio, Cargo, Git et tableau de bord Solid. Réutiliser la vérification d’identité et le suivi de publication existants. Partager la classification des réponses entre les deux parcours de remise. Transmettre à l’orchestrateur un résultat de conflit distinct et lui faire demander la synchronisation à l’adaptateur de publication via l’interface interne. Aucune nouvelle dépendance.

## Vérification de la constitution

Les exigences Symphony figurent dans la spec. Le résultat typé et le contexte de reprise maintiennent les règles d’ordonnancement dans le cœur et les accès GitHub dans l’adaptateur. Le git authentifié réutilise l’isolation de publication. Les tests emploient des doubles locaux Rust et JavaScript. README documente la politique d’accès. Vérification Cargo et interface dans devenv quand l’environnement est accessible.

## Phases de conception

- [Recherche](research.md) — ordre des garde-fous, transport et relances.
- [Modèle](data-model.md) — contrat interne du conflit et contexte de reprise.
- [Contrat observable](contracts/recovery.md) — remise, synchronisation et tableau de bord.
- [Validation](quickstart.md) — scénarios et commandes.

| Zone | Fichiers |
| --- | --- |
| Vérification et Git isolé | `src/adapters/github/publish/review.rs`, `src/adapters/github/publish.rs`, `src/adapters/github/publish/tests.rs` |
| Planification et prompt commun | `src/agent.rs`, `src/main.rs`, `src/orchestrator.rs`, `src/workspace.rs`, `tests/orchestration.rs` |
| Visibilité et documentation | `src/dashboard.rs`, `dashboard/src/labels.js`, `dashboard/src/detail.test.js`, `README.md`, `specs/018-dashboard-activity-git-detail/contracts/dashboard.md` |

La conception maintient les frontières d’intégration, la copie dédiée et le modèle de relance en mémoire, conformément aux principes I à V.
