# Plan GH-77 — Logs d’échec CI pour la revue GitHub

## Contexte technique

Rust, Tokio, reqwest et serde_json existants. L’adaptateur GitHub côté hôte enrichit la sortie de l’outil de revue. Les types et le transport restent dans l’adaptateur. Le code de configuration lui transmet les valeurs des identifiants déjà connus du service.

## Constitution

- I. Symfony §15.3 s’applique aux secrets en entrée, dans le transport et dans la réponse.
- II–III. Adaptateur en Rust et validation Cargo dans devenv quand accessible.
- IV. La lecture CI existante est réutilisée par le suivi et le diagnostic. Les décisions de relance restent dans l’orchestrateur et la lecture des logs dans l’adaptateur.
- V. Les tests simulent les cas nominaux et les échecs de GitHub. Les tests de transport utilisent les sockets locaux de la CI.

## Phases

1. Valider le format de la réponse GitHub et la stratégie de téléchargement dans [research.md](research.md).
2. Définir les [données](data-model.md), le [contrat](contracts/ci-feedback.md) et la [validation](quickstart.md).
3. Dans `src/adapters/github/publish/review.rs`, réutiliser la sélection du dernier run vérifiée à la remise. Ajouter au retour de revue un diagnostic distinct des observations qui pilotent la remise.
4. Dans l’adaptateur de publication, paginer les jobs de la dernière tentative, classer les conclusions, puis récupérer au plus trois logs. Appliquer le bornage et le nettoyage avant sérialisation.
5. Couvrir les nouveaux comportements dans les tests unitaires de revue et dans `tests/github_contract.rs`. Documenter les droits requis dans le README.

La conception conserve les interfaces d’orchestration et ne nécessite aucune nouvelle dépendance.
