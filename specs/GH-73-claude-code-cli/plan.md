# Plan GH-73 — Claude Code CLI

## Résumé

Brancher un quatrième moteur sur les interfaces `Agent`, `Run`, `SessionEvent` et `Outcome`. Les échanges propres à Claude restent dans son adaptateur.

## Contexte technique

Rust 2024, Tokio, serde_json et outils existants de Meloetta. Aucun ajout de dépendance. Utiliser Cargo et devenv quand le sandbox le permet. Exécuter localement les cibles autorisées et réserver `github_contract` à `nix.yml`.

## Constitution

- I. Appliquer les sections de Symphony identifiées dans la spécification. Les décisions de protocole propres à Claude sont consignées dans [la recherche](research.md).
- II–III. Adaptateur Rust, tests Cargo et définition devenv existante.
- IV. L’orchestrateur garde la responsabilité de la bascule, de l’inactivité, de la durée réelle et de la remise persistante. Le canal GitHub reste côté service.
- V. Les tests de contrat couvrent les trames de CLI, les résultats et le cycle de vie. Le parcours de publication s’appuie sur le client simulé du module GitHub et une vérification du transport dans la cible CI.

## Structure et phases

1. Ajouter la configuration, les validations et la sélection dans `src/workflow.rs` et `src/main.rs`.
2. Créer `src/adapters/claude.rs` pour le lancement, la lecture du flux, la normalisation, le contrôle d’arrêt et la publication.
3. Raccorder le seuil d’inactivité, les motifs et la durée fournie par l’agent dans `src/orchestrator.rs` et `src/agent.rs`. Conserver les métriques de durée réelle de Symphony et journaliser en plus la durée déclarée par Claude.
4. Mettre à jour les libellés, les rapports GitHub et `README.md`. Étendre les tests locaux et le contrat CI.

Les protocoles externes restent propres à leurs adaptateurs. Les événements internes ne transportent que des valeurs normalisées. La conception respecte les cinq principes après revue.

## Artefacts

[Recherche](research.md) · [Données](data-model.md) · [Contrat](contracts/claude.md) · [Validation](quickstart.md)
