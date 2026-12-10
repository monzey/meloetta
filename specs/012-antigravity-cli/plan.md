# Plan — Agent local Antigravity CLI

**Branche** — `meloetta/GH-26` · [Spécification](spec.md)

## Contexte technique

Rust, Tokio et les outils standard du dépôt suffisent. Aucun nouveau paquet. Validation Cargo dans devenv quand il est accessible, doublée par la recette opérateur. L’exécutable Antigravity est fourni par l’opérateur sur Linux.

## Architecture

- `src/workflow.rs` valide `agent.kind` et les paramètres sélectionnés. `src/main.rs` construit l’adaptateur et effectue son précontrôle au chargement comme au rechargement. Les tentatives déjà lancées gardent leur moteur.
- `src/adapters/antigravity.rs` échange un prompt puis des événements NDJSON avec le processus officiel. Il lit les deux sorties en parallèle, traduit les résultats en événements et issues du contrat `Agent` et réutilise la terminaison de groupe de l’adaptateur Codex.
- `src/orchestrator.rs` garde la réconciliation, l’arrêt sur inactivité, le retrait et les relances. Après un succès local, il inscrit la remise dans la copie via `src/workspace.rs`. Une dernière lecture confirme l’éligibilité si le tracker répond. L’admission vérifie le marqueur aux sondages et aux relances. Un défaut de persistance produit un échec et bloque la tentative dans le processus.
- `src/dashboard.rs` et `dashboard/src/App.svelte` indiquent le moteur actif et l’absence de compteurs équivalents. Les totaux et la durée Codex excluent Antigravity. Les journaux identifient le moteur avec les codes d’échec et l’activité de session.

## Constitution

- I. La spécification cible les sections Symphony concernées. Le choix du moteur, la remise locale et les délais sont documentés dans la [recherche](research.md) et le [contrat](contracts/workflow.md).
- II et III. L’agent et le cycle de vie restent en Rust et se valident par Cargo. devenv et les dépendances existantes suffisent.
- IV. Le protocole NDJSON et la politique CLI restent dans l’adaptateur. Le cœur ne reçoit que des événements et des issues internes. Le mécanisme de remise peut être testé avec un double du contrat `Agent`.
- V. Les tests de contrat couvrent le lancement, la fin et les erreurs. Les tests d’orchestration observent le cycle de vie, les relances et le tableau de bord. La [recette](quickstart.md) couvre le binaire authentifié.

## Phases

1. Confirmer le contrat headless, les types configurés et les choix de reprise.
2. Implémenter et tester le précontrôle et l’adaptateur.
3. Vérifier l’attribution des métriques et la remise persistante sur le chemin d’exécution normal.
4. Valider le diff, les suites de tests et la recette documentée.

[Modèle](data-model.md) · [Contrat](contracts/workflow.md) · [Validation](quickstart.md)
