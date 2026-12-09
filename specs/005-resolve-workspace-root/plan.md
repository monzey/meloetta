# Plan de résolution de `workspace.root` depuis le workflow

**Branche Git** — `main` · **Date** — 2026-12-08 · **Spécification** — [GH-10](spec.md)

## Résumé

Résoudre les chemins locaux pendant `Workflow::load`. Donner à la racine relative le dossier
du workflow sélectionné comme base. Appliquer les validations existantes à la racine obtenue.

## Contexte technique

Rust, édition 2024, sous Linux. Réutilisation de la bibliothèque standard, des types de
configuration YAML et du gestionnaire d’espaces existants. La modification s’exécute une fois
au chargement, sans état supplémentaire. Les tests Cargo utilisent des fichiers temporaires
et le binaire Meloetta, avec des valeurs d’environnement propres au processus de test.

## Vérification de la constitution

| Principe | Vérification avant et après conception |
| --- | --- |
| I. Conformité à Symphony | La spécification couvre §5.3.3, §6.1, §9.1 et §9.5. Les décisions locales figurent dans [research.md](research.md). |
| II. Rust | La résolution et les tests restent en Rust et passent par Cargo. |
| III. devenv | Utiliser l’environnement versionné pour la revue et signaler tout blocage. |
| IV. Indépendance | La résolution intervient dans le chargeur. Aucune modification du suivi des tickets, de l’agent ni de l’ordonnanceur. |
| V. Validation | Vérifier les résultats nominaux et les refus avec des tests locaux, selon §17.1 et §17.2. |

La conception respecte les cinq principes et conserve les dépendances existantes.

## Structure et phases

- Phase 0 — [Décisions](research.md) tirées du profil MVP et de Symphony.
- Phase 1 — [Modèle](data-model.md), [contrat](contracts/configuration.md) et [recette](quickstart.md).
- Phase 2 — [Tâches](tasks.md) de test, d’implémentation et de validation.

| Fichier | Responsabilité |
| --- | --- |
| `src/workflow.rs` | Développer les chemins locaux dans `Workflow::load`. Résoudre le dossier du fichier sélectionné pour une racine relative. |
| `src/main.rs` | Sélectionner le fichier et transmettre les paramètres obtenus à `Workspaces::new` via le parcours existant. |
| `src/workspace.rs` | Contrôler et créer la racine. Conserver les protections existantes. |
| `tests/workspace.rs` | Vérifier les chemins créés, les expansions et les refus depuis le binaire. |
| `tests/workflow.rs` | Vérifier le chargement direct et la conservation des champs hors chemins. |
| `README.md` | Indiquer les bases de résolution et les expansions dans les instructions de lancement. |
