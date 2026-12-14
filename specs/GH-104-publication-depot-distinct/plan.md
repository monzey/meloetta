# Plan — Publier dans un dépôt distinct du tracker

**Spécification** [GH-104](spec.md)

## Contexte technique

Rust, Cargo, Tokio et les adaptateurs GitHub existants. La configuration YAML et le format de reprise restent compatibles avec les workflows et enregistrements à dépôt unique. Aucune nouvelle dépendance.

## Vérification de la constitution

| Principe | Application |
|---|---|
| I. Symphony | Le dépôt de publication est un choix de préparation (§9.3). Le plan conserve la reprise (§7.4), les copies dédiées (§9.5) et les écritures hébergées (§11.5). |
| II. Rust | La configuration, l’adaptateur et les tests utilisent Rust et Cargo. |
| III. devenv | Le contrôle Cargo s’exécute dans devenv quand cet environnement est utilisable. |
| IV. Intégrations | Les chemins GitHub, les branches et l’origine de la PR restent dans l’adaptateur. Le cœur compare le contexte de reprise. |
| V. Validation | Tests avec API en mémoire, dépôts Git locaux et doubles d’orchestration. La suite HTTP complète s’exécute dans le job `test` de `nix.yml`. |

## Conception

- Lire `github_publish.repository` dans `src/workflow.rs`. Relier la publication et la synchronisation à la destination effective dans `src/main.rs`.
- Donner à l’adaptateur une destination Git et API pour la PR et une destination API pour les écritures du tracker, avec le jeton de publication existant.
- Construire le lien d’origine depuis le tracker configuré. Pour deux dépôts distincts, inclure le tracker dans la branche, exiger le lien exact dans la section de publication et exposer le préfixe du tracker au prompt livré pour `Closes`. À dépôt unique, reprendre les branches historiques et les références courtes.
- Comparer les destinations effectives lors du rechargement et de la reprise. Un ancien enregistrement sans champ de publication spécifique utilise son tracker.
- Couvrir les routes des deux dépôts, la collision d’identités, le changement de configuration et la reprise. Documenter les droits dans `README.md`.

## Artefacts

[Recherche](research.md) · [Données](data-model.md) · [Contrat](contracts/publication.md) · [Validation](quickstart.md)

La vérification de la constitution reste satisfaite après la conception. Les nouvelles décisions de ciblage GitHub restent dans l’adaptateur et les doubles locaux couvrent le cycle de vie.
