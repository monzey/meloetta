# Plan — Tableau de bord local en direct

**Branche** — `meloetta/GH-24` | [Spécification](spec.md)

## Architecture

L’orchestrateur garde son état d’exécution et produit une projection publique seulement lorsque le serveur est actif. Les transitions existantes alimentent les derniers événements et résultats. Le snapshot reprend les sessions, les relances et les compteurs issus de GH-11. Les échéances et la durée active dérivent d’une horloge monotone. Les horodatages exposés sont en UTC.

Un canal Tokio `watch` retient uniquement la dernière projection partagée. Axum lit cette valeur via GET et s’en sert pour diffuser l’état au moment de la connexion puis à chaque changement. La durée active et les délais sont calculés à la lecture. Le navigateur ouvre le flux après avoir chargé l’instantané initial. Le premier message complet à chaque connexion constitue la resynchronisation.

Le frontend utilise Svelte 5, Vite et le composant Collapsible d’Ark UI. Les builds distribués compilent le frontend et intègrent les fichiers produits à l’exécutable. Une compilation Cargo seule permet les tests de l’API sans outils JavaScript.

Le démarrage journalise un éventuel échec d’ouverture de l’écoute et poursuit l’orchestration sans serveur, conformément à Symphony §14.2.

## Constitution

- I. Les comportements respectent Symphony §13.3–13.7. Les choix facultatifs sont décrits dans [research.md](research.md).
- II. Rust et Cargo portent la projection, les routes et leurs tests. JavaScript est limité à la page demandée.
- III. devenv fournit Node.js et la chaîne Rust. Les dépendances sont verrouillées pour les builds.
- IV. L’adaptateur GitHub émet des faits de publication et de CI typés, après vérification par ses requêtes existantes. L’orchestrateur n’interprète aucun protocole GitHub.
- V. Les tests vérifient les changements observables avec des doubles, sans utiliser de credentials. Les vérifications du build frontend font partie de la CI.

## Fichiers

- `src/dashboard.rs` et `src/orchestrator.rs` pour la projection, les routes et le flux.
- `src/agent.rs` et `src/adapters/` pour les observations de publication et CI.
- `src/main.rs` et `src/workflow.rs` pour l’écoute facultative.
- `dashboard/`, `build.rs`, `package.nix`, `devenv.nix` et `.github/workflows/` pour la page et sa distribution.
- [Modèle](data-model.md), [contrat](contracts/dashboard.md) et [validation](quickstart.md).

## Phases

1. Préparer les dépendances et les types de la projection.
2. Projeter les transitions et brancher les observations CI.
3. Servir l’API, le flux et la page avec une écoute facultative, puis vérifier les scénarios et les builds.
