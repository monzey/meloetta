# Plan d’implémentation du MVP d’orchestration

**Branche Git** — `main` · **Dossier Spec Kit** — `001-orchestration-mvp` · **Date** — 2026-12-07

**Entrée** — [Spécification du MVP](spec.md)

## Résumé

Faire prendre en charge un ticket GitHub Issues par Codex dans une copie locale du dépôt configuré.
Le service réserve un seul créneau, relit les tickets en cours, programme les relances et journalise
le résultat. La première tranche relie le cœur à des doubles locaux. Les deux adaptateurs réels sont
branchés ensuite sur les mêmes contrats.

## Contexte technique

| Sujet | Choix |
| --- | --- |
| Langage et environnement | Rust stable, édition 2024, Cargo. La révision nixpkgs verrouillée par devenv fixe la chaîne d’outils. Versionner `devenv.nix`, `devenv.yaml`, `devenv.lock` et `Cargo.lock`. |
| Exécution | Linux, un binaire au premier plan. Tokio pour l’horloge, l’arrêt, les sous-processus et les entrées-sorties asynchrones. |
| Configuration | Front matter YAML et corps de `WORKFLOW.md`. Serde et `yaml_serde` pour la configuration, `liquid` pour le rendu strict. |
| Intégrations | `reqwest` avec TLS Rustls pour GitHub, `serde_json` pour les échanges JSON, exécutable Codex pour l’app-server. `time` pour valider et comparer les dates RFC 3339. |
| Espaces et journaux | Git CLI pour cloner un dépôt local, `sha2` pour les suffixes stables, `tracing` et `tracing-subscriber` pour les journaux structurés. |
| État et tests | Coordination et échéances en mémoire, copies Git sur disque. Tests Cargo avec horloge contrôlée, gestionnaire simulé et faux app-server. Recette réelle explicite. |
| Cadence et capacité | Un dépôt, une instance, un créneau. Première lecture immédiate puis 30 s par défaut. Les échéances de relance sont traitées indépendamment de la cadence de lecture. |

## Vérification de la constitution

Les principes I à V passent la revue avant recherche et après conception. La spécification rattache
les exigences à Symphony. Le contrat de configuration relève les écarts assumés du jalon. Le code
du service et des adaptateurs sera en Rust, les commandes de recette passent par devenv et les
intégrations implémentent les interfaces testées par les doubles. Les dépendances et la politique
d’accès sont motivées dans la [recherche](research.md). La [recette](quickstart.md) couvre les trois
scénarios et les cinq critères de réussite.

## Structure du projet

### Documentation

```text
specs/001-orchestration-mvp/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
└── contracts/
    ├── configuration.md
    └── integrations.md
```

### Code source prévu

```text
Cargo.toml
devenv.nix
devenv.yaml
src/
├── main.rs          # arguments, assemblage, arrêt
├── lib.rs           # accès aux composants pour les tests
├── workflow.rs      # chargement, validation, rendu
├── orchestrator.rs  # état, cadence, réservation, relance
├── workspace.rs     # création, clone, réutilisation, nettoyage
├── tracker.rs       # types et interface de suivi
├── agent.rs         # interface et événements de session
└── adapters/
    ├── github.rs
    └── codex.rs
tests/
├── orchestration.rs
├── github_contract.rs
├── codex_contract.rs
└── fixtures/
```

Une crate suffit. Le cœur possède seul les transitions d’état. Les opérations longues remontent
leurs résultats par événements identifiés par tentative afin que la lecture des tickets et l’arrêt
restent possibles pendant une session.

## Séquence de réalisation

1. Installer la chaîne devenv et les fixtures. Charger et valider le workflow. Préparer un clone
   local isolé et vérifier la réutilisation après échec.
2. Relier le cœur aux doubles et passer les scénarios de priorité, déduplication, relance et retrait
   avec horloge contrôlée. Tester l’échec de lecture et les événements de tentative obsolètes.
3. Brancher GitHub Issues puis Codex, avec fixtures de pagination, de réponses et d’événements.
   Tester la fermeture des processus et la séparation des secrets.
4. Exécuter la recette sur un dépôt de test et des tickets dédiés. Vérifier la modification sur
   le parcours nominal, puis vérifier séparément l’arrêt pendant un tour actif dans les cas
   terminal et non terminal.
