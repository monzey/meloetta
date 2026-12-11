# Plan — Détecter les conflits après la remise en revue (GH-62)

**Branche** `meloetta/GH-62` · [Spécification](spec.md)

## Résumé et contexte technique

Rust, Tokio, Cargo, Git et devenv. Le service liste périodiquement les PR prêtes dans le dépôt et vers la branche configurés. L’adaptateur GitHub vérifie le marqueur de publication, la branche du ticket, le SHA distant et le HEAD local. L’orchestrateur valide l’issue et la propriété de la copie. Le premier conflit confirmé crée une relance persistée. Cette relance réutilise la synchronisation de GH-42, remet la PR en brouillon et rétablit le label avant le démarrage de l’agent. La publication et la remise sur le nouveau SHA empruntent leur parcours actuel.

## Vérification de la constitution

Les exigences Symphony sont explicites dans la spécification. L’orchestrateur garde la réservation, la planification et l’éligibilité. Les lectures, écritures et types spécifiques à GitHub restent dans son adaptateur. Les tests emploient des doubles sans socket. Aucune nouvelle dépendance ni permission GitHub supplémentaire. Les vérifications locales utilisent Cargo dans devenv quand il est accessible. La suite avec sockets est exécutée en CI.

## Phases de conception

- [Recherche](research.md) — découverte et reprise.
- [Modèle](data-model.md) — publication vérifiée et relance.
- [Contrat observable](contracts/review-follow-up.md) — périmètre, réactivation et remise.
- [Validation](quickstart.md) — scénario et contrôles.

| Zone | Fichiers |
| --- | --- |
| Interfaces internes et branchement | `src/agent.rs`, `src/tracker.rs`, `src/main.rs` |
| Périmètre et écritures GitHub | `src/adapters/github.rs`, `src/adapters/github/publish/review.rs`, `src/adapters/github/publish/tests.rs` |
| Réservation, relance et reprise | `src/orchestrator.rs`, `src/orchestrator/recovery.rs`, `tests/orchestration.rs` |
| Comportement exposé | `README.md` |

La conception respecte les principes I à V après définition du modèle et du contrat.
