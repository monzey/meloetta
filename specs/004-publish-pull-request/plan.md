# Plan d'implémentation — Publier une pull request

**Ticket** GH-12 · **Copie** fournie par Meloetta · **Spécification** [spec.md](spec.md)

## Résumé

Le workflow demande à Codex de vérifier et de préparer le commit, puis d'appeler `github_publish`. Le serveur hôte lie l'appel au ticket et à sa copie. L'adaptateur GitHub vérifie la destination, pousse la révision sur `meloetta/GH-<numéro>` et renvoie la PR. L'orchestrateur reçoit un résultat générique de passage en revue.

## Contexte technique

Rust, Tokio, serde_json et reqwest déjà présents. Le Git hôte, déjà requis, transfère le commit via un dépôt tampon isolé. Le protocole expérimental de l'app-server est opt-in lorsque la publication est configurée. Le dépôt des issues est l'unique dépôt autorisé, et `github_publish.base` fixe la branche cible. Le jeton d'écriture est fourni séparément au processus Meloetta.

La configuration refuse la base `meloetta` et les bases sous `meloetta/` sans distinction de casse. Une branche Git `meloetta` empêcherait la création des branches `meloetta/GH-<numéro>`.

## Vérification de la constitution

| Principe | Vérification |
| --- | --- |
| I | §§ 2.2, 3.2, 10.5, 11.5 de Symphony. Décision dans le workflow, protocole dans Codex, écritures dans GitHub. |
| II et III | Code Rust, Cargo et contrôles dans devenv quand ses entrées sont disponibles. |
| IV | Le cœur fournit le ticket normalisé et traite un résultat générique. Les types et appels GitHub restent dans les adaptateurs. |
| V | Faux app-server, faux transport REST GitHub, dépôt Git bare local. Tests du parcours nominal, de la reprise, des refus et du routage après revue. |
| Observabilité | Les journaux de publication portent `issue_id` et `issue_identifier` conformément à Symphony §13.1. Le test de refus vérifie ces champs et l'absence des accès factices. |
| Contraintes | Aucune nouvelle dépendance. Préconditions, accès et contrat documentés dans README et le contrat de fonctionnalité. |

## Phases et structure

1. **Recherche et conception** — [research.md](research.md), [data-model.md](data-model.md), [contrat](contracts/github-publish.md) et [quickstart.md](quickstart.md).
2. **Implémentation** — Activation et prompt dans `src/workflow.rs` et `WORKFLOW.md`, assemblage dans `src/main.rs`. `src/adapters/codex.rs` annonce l'outil, contrôle le thread et le tour, et propage le résultat. `src/adapters/github/publish.rs` valide le commit et la destination, et réalise le push et la PR. `src/agent.rs` et `src/orchestrator.rs` véhiculent le ticket et gèrent le passage en revue générique.
3. **Vérification** — `tests/workflow.rs`, `tests/orchestration.rs`, faux app-server et tests de publication dans l'adaptateur. Vérifier format, tests et diff contre les critères d'acceptation.

La description de la PR comporte une section gérée avec le SHA et les vérifications. Après le push, l'adaptateur relit la PR réutilisée et revérifie son périmètre avant d'actualiser la section. La mise à jour conserve les notes de revue présentes dans la description relue, y compris celles ajoutées pendant le push. Le backend peut ainsi terminer la remise en revue même si le push a réussi et que l'actualisation a échoué.

Après le push, la lecture de la PR réutilisée et les réponses de création et d'actualisation doivent confirmer le SHA demandé dans `head.sha`. Un écart bloque la remise et permet une nouvelle demande. Celui détecté lors de la relecture empêche toute actualisation de la description.

Pour calculer la description à écrire, la relecture doit fournir un champ `body` de type chaîne ou explicitement `null`. Un champ absent ou d'un autre type bloque l'actualisation.

L'adaptateur Codex enregistre la première publication réussie comme remise en revue. Le tour peut se terminer pour restituer le lien. Toute demande de publication supplémentaire dans cette tentative est refusée avant d'appeler GitHub. Hors annulation par l'orchestrateur, la remise confirmée prime sur le code de sortie de l'app-server.
