# Plan — Accepter un chemin de workflow positionnel (GH-34)

[Spécification](spec.md)

## Résumé et contexte technique

Étendre l’analyseur Rust dans `src/main.rs`. Le chemin sélectionné reste un
`PathBuf` issu de `args_os`. La CLI transmet ce chemin au démarrage existant.
Le chargeur dans `src/workflow.rs` ajoute le chemin au diagnostic de lecture.
L’aide partage la même syntaxe que le message d’usage. Le README illustre le
lancement par défaut et les deux formes explicites.

Les tests d’analyse vérifient le chemin et le port retenus. Les tests de
`tests/cli.rs` exécutent le binaire avec des fichiers temporaires et s’arrêtent
avant la connexion au suivi ou l’ouverture du tableau de bord. Cargo exécute
les contrôles dans le profil devenv quand il est accessible.

## Vérification de la constitution

| Principe | Vérification |
| --- | --- |
| I — Symphony | La sélection et les diagnostics suivent les §5.1 et §17.7. La priorité du port suit les §13.7 et §18.2. |
| II — Rust | L’analyseur, le chargeur et les tests utilisent Rust et Cargo. |
| III — devenv | Les outils et la configuration devenv du projet suffisent. |
| IV — Intégrations | Le changement intervient avant la configuration des adaptateurs. |
| V — Validation | Le contrat couvre la sélection, la priorité du port, les conflits, les fichiers absents et l’aide. |

## Structure et conception

| Fichier | Responsabilité |
| --- | --- |
| `src/main.rs` | Analyse des arguments, aide et tests du port. |
| `src/workflow.rs` | Diagnostic du chemin au point de lecture. |
| `tests/cli.rs` | Contrat observable du binaire sans service externe. |
| `README.md` | Recettes de lancement. |

- Phase 0 — [Décisions techniques](research.md).
- Phase 1 — [Données de lancement](data-model.md), [contrat CLI](contracts/cli.md)
  et [guide de validation](quickstart.md).

La conception satisfait les cinq principes après vérification du contrat et
du modèle. Elle réutilise les dépendances existantes.
