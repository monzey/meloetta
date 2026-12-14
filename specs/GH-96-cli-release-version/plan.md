# Plan — Version de Meloetta (GH-96)

**Date** — 2026-12-13

**Entrée** — [Spécification GH-96](spec.md)

## Résumé

Faire retourner une action de version au parseur CLI, puis afficher la valeur embarquée
avant le démarrage du service. Le build statique de release reçoit le tag et le contrôle
s’exécute sur le binaire extrait, avant publication.

## Contexte technique

- Rust (édition 2024), Cargo et devenv. Le workflow de release cible Linux x86_64 musl.
- Le script `build.rs` utilise `cargo:rustc-env` pour embarquer la version et
  `cargo:rerun-if-env-changed` pour réagir à un changement de `MELOETTA_VERSION`.
- Une fonction partagée avec les tests résout la version à partir de la variable de build
  et de `CARGO_PKG_VERSION`. Elle appartient aux sources incluses par le paquet Nix.
- Le workflow passe `RELEASE_TAG` au seul build statique et compare le résultat de
  `--version` à `meloetta ${RELEASE_TAG#v}` après extraction.
- La sélection Cargo locale exclut les cibles réseau et inclut les tests du ticket.
  Le workflow `nix.yml` exécute la suite complète.

## Contrôle de la constitution

| Principe | Application |
|-----------|-------------|
| I. Conformité à Symphony | Le parseur conserve la sélection du workflow, le port et les codes de sortie de §5.1, §13.7 et §17.7. |
| II. Rust et Cargo | Le script de build, le parseur et les tests utilisent Rust standard et Cargo, sans dépendance supplémentaire. |
| III. devenv | La validation utilise l’environnement devenv lorsqu’il est disponible. |
| IV. Indépendance des intégrations | La consultation se termine avant l’initialisation des adaptateurs. |
| V. Validation des comportements | Les deux alias, l’aide, la résolution de version et la compatibilité CLI sont couverts par des tests. La release vérifie le contenu de l’archive. |

## Structure et phases

- **Recherche** — [Décisions de compilation et de CLI](research.md).
- **Conception** — [Valeurs de version](data-model.md), [contrat CLI et release](contracts/version.md)
  et [guide de validation](quickstart.md).
- **Implémentation** — `build.rs`, `src/build_version.rs`, `src/main.rs`, `tests/build_version.rs`,
  `tests/cli.rs`, `.github/workflows/release.yml` et `README.md`.

Le contrôle de la constitution reste satisfait après conception. Le build réutilise le script
d’assemblage existant et la vérification s’insère avant l’étape de publication existante.
