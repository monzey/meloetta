# Plan — Valider un ticket jusqu’à la PR

**Ticket** GH-16 · **Spécification** [spec.md](spec.md)

## Résumé

L’app-server expose `validate_ticket` si l’opérateur configure un lanceur. Meloetta vérifie le HEAD demandé et exécute la suite de l’hôte. L’adaptateur Codex conserve le SHA réussi dans la tentative et le vérifie avant tout appel à l’adaptateur GitHub. L’orchestrateur traite un empêchement comme une suspension locale persistante.

## Contexte technique

Rust, Tokio, serde et Git existants. Configuration facultative dans le workflow chargé côté hôte. Arguments fixes et deux paramètres positionnels fournis par Meloetta, copie et SHA. Le lanceur de recette utilise Bubblewrap sur Linux et une chaîne Rust approvisionnée via devenv. Il accède à la copie en lecture seule et exécute la suite dans un checkout jetable créé à partir du SHA. Le délai et l’annulation terminent le groupe du lanceur.

## Vérification de la constitution

| Principe | Décision |
| --- | --- |
| I | Symphony §§ 8.4–8.5, 10.6, 11.5, 13 et 17. Le workflow demande la remise en revue, l’orchestrateur gère le créneau et applique le nettoyage si le tracker confirme la fermeture. |
| II et III | Service en Rust et tests Cargo. Recette avec les dépendances préparées dans devenv. |
| IV | Résultat générique dans le cœur et outils dynamiques dans l’adaptateur. Le transport GitHub reste dans son adaptateur. |
| V | Faux app-server, lanceur local et transport GitHub simulé. Tests de reprise avec un faux tracker. |
| Contraintes | Aucune nouvelle dépendance Rust. Bubblewrap isole la recette Linux. Le contrat documente les accès et le code de sortie. |

## Structure et phases

- [Recherche](research.md), [modèle](data-model.md), [contrat](contracts/validation.md), [recette](quickstart.md).
- `src/validation.rs`, `src/workflow.rs`, `src/adapters/codex.rs`, `src/main.rs` et `WORKFLOW.md` pour la validation et son intégration à la publication.
- `src/agent.rs`, `src/orchestrator.rs` et `src/workspace.rs` pour conserver et lever la suspension.
- `tests/workflow.rs`, `tests/orchestration.rs`, `tests/fixtures/fake_publish_app_server.sh` et `src/adapters/github/publish/tests.rs` pour les contrôles observables.
- `scripts/validate-meloetta.sh` et `README.md` pour la recette et l’exploitation.
