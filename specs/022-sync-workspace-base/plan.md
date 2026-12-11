# Plan d’implémentation — Synchronisation de la base des nouvelles copies

**Branche** : `meloetta/GH-54`
**Spécification** : [spec.md](spec.md)

## Résumé

Configurer une opération facultative de préparation dans `Workspaces`. Le point de composition lui fournit le publisher hôte lorsque `github_publish` est actif. Seul le répertoire provisoire reçoit la synchronisation initiale.

## Contexte technique

Rust, Tokio et Git. Aucune nouvelle dépendance. Pour la création avec publication, cloner la source locale sans checkout, récupérer la branche dans un dépôt Git nu temporaire et importer la révision par transport local sans authentification. Positionner le HEAD et matérialiser le contenu avant de renommer la copie. Conserver une référence au point de départ pour le calcul des commits du ticket dans le tableau de bord.

## Vérification de la constitution

- I — La spec couvre Symphony §9.2, §9.3, §9.5 et §15.3. Les choix de récupération, d’isolation et de relance sont documentés dans [research.md](research.md).
- II et III — Utiliser Rust et Cargo. Exécuter les contrôles avec devenv lorsqu’il est disponible.
- IV — Définir l’opération côté workspace et garder la destination, le protocole et le jeton dans le publisher.
- V — Tester avec des dépôts Git locaux et un double d’opération pour le backoff. Vérifier également l’isolation avec un jeton factice.

## Structure

- `src/workspace.rs` — opération facultative, ordre de création, erreur typée et référence de départ.
- `src/adapters/github/publish.rs`, `src/adapters/mod.rs` — récupération authentifiée bornée, transfert local et filtrage des variables réservées à l’hôte.
- `src/main.rs`, `src/orchestrator.rs` — branchement conditionnel, application de la configuration courante à la relance et classification temporaire.
- `src/adapters/github/publish/tests.rs`, `tests/orchestration.rs` — contrats Git et orchestration.
- `README.md`, `WORKFLOW.md` — comportement opérateur.

## Phases et validation

1. Décrire le modèle et les décisions. Préserver le contrat de création et de reprise.
2. Ajouter la couverture locale, puis brancher l’opération et son traitement d’erreur.
3. Vérifier les scénarios du [guide](quickstart.md) et la suite Cargo. Relire le diff et documenter toute limite de validation.

Les décisions de conception respectent les cinq principes. Les interfaces publiques et le schéma du workflow restent identiques.
