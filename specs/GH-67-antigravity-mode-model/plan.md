# Plan — Configurer le mode et le modèle Antigravity

**Branche** — `meloetta/GH-67` | **Date** — 2026-12-13 | **Spécification** — [GH-67](spec.md)

## Résumé

Charger les deux champs optionnels dans `src/workflow.rs` et les transmettre à `agy` depuis `src/adapters/antigravity.rs`. La reconstruction de l’adaptateur lors d’un rechargement réussi applique les valeurs aux prochaines tentatives.

## Contexte technique

- Rust édition 2024, Cargo et l’environnement devenv du dépôt.
- Désérialisation YAML et lancement de processus avec les dépendances existantes.
- Profil conservé dans `WORKFLOW.md`. Aucune configuration hôte supplémentaire pour Meloetta.
- Tests locaux avec un exécutable de test et un tracker en mémoire. La CI valide la suite complète.

## Vérification de la constitution

Les critères sont satisfaits avant la conception et après la définition du [contrat](contracts/antigravity.md).

- **I** — La spécification rattache le chargement et le rechargement à Symphony §6.2–6.3 et §17.1.
- **II–III** — Le changement repose sur Rust, Cargo et l’environnement devenv existants.
- **IV** — Les drapeaux et le lancement restent dans l’adaptateur. Le test de rechargement utilise les interfaces internes et un tracker local.
- **V** — Les tests couvrent la validation, les arguments du processus et la transition entre profils valides et invalides. Le README documente les prérequis et le comportement de la CLI.

## Phase 0 — Recherche

Les [décisions](research.md) définissent la validation locale du profil, l’usage du mécanisme de rechargement existant et la documentation des prérequis de la CLI.

## Phase 1 — Conception

- [Modèle de données](data-model.md) et [contrat entre le workflow et la CLI](contracts/antigravity.md).
- `src/workflow.rs` charge les chaînes optionnelles et rejette les valeurs invalides avant leur application.
- `src/adapters/antigravity.rs` conserve les réglages de la tentative et ajoute les arguments à la commande existante.
- `tests/workflow.rs` vérifie le contrat de chargement. `tests/antigravity_contract.rs` et son script sous `tests/fixtures/` vérifient le lancement et le rechargement.
- `README.md` présente la priorité des réglages et les prérequis d’`auto`. La [recette](quickstart.md) décrit les contrôles.
