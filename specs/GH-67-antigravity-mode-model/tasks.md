# Tâches — Configurer le mode et le modèle Antigravity

## Phase 1 — Préparation

- [X] T001 Vérifier la copie du ticket, le chemin du profil et les cibles locales de la [recette](quickstart.md).

## Phase 2 — Fondations

- [X] T002 Confirmer la construction de l’adaptateur lors d’un rechargement valide dans `src/main.rs` et le traitement des rechargements invalides dans `src/orchestrator.rs` (FR-004).

## Phase 3 — US1 Choisir les paramètres d’exécution

**Test indépendant** — Vérifier la lecture du profil et les arguments du processus pour les quatre combinaisons de présence des champs.

- [X] T003 [P] [US1] Tester les deux modes autorisés, les omissions et les modes, modèles et types rejetés dans `tests/workflow.rs` (FR-001, FR-002, SC-002).
- [X] T004 [P] [US1] Enregistrer les arguments du faux processus dans `tests/fixtures/fake_antigravity.sh` et tester les quatre combinaisons dans `tests/antigravity_contract.rs` (FR-003, SC-001).
- [X] T005 [US1] Ajouter les deux chaînes optionnelles dans `src/workflow.rs`. Pour le mode, « Si présent, exactement `accept-edits` ou `auto`. » Pour le modèle, « Si présent, au moins un caractère hors espace. La chaîne est transmise telle quelle. » Rejeter les valeurs nulles explicites et les types autres qu’une chaîne (FR-001, FR-002).
- [X] T006 [US1] Ajouter les arguments distincts et conditionnels à la commande dans `src/adapters/antigravity.rs` (FR-003).

## Phase 4 — US2 Appliquer le changement pendant le service

**Test indépendant** — Observer deux lancements avec des profils différents dans le même service, avec une sauvegarde invalide entre les deux.

- [X] T007 [US2] Tester le rechargement valide, la suspension du dispatch et la réconciliation lors d’une erreur puis la reprise après restauration exacte du dernier profil valide avec le faux processus dans `tests/antigravity_contract.rs` (FR-004, SC-003).

## Phase 5 — Documentation et validation

- [X] T008 Documenter les deux champs, la priorité et l’omission du mode explicite et les prérequis d’`auto` dans `README.md` (FR-005).
- [X] T009 Relire le diff selon `spec.md` et `plan.md`, puis exécuter les vérifications de `quickstart.md` et contrôler le format Rust.

## Dépendances et progression

T001 et T002 précèdent US1. T003 et T004 peuvent être préparées sur des fichiers distincts. T005 précède T006. US2 réutilise le faux processus et les réglages d’US1. US1 suffit à choisir un profil au démarrage. US2 vérifie le changement à chaud. La documentation et les contrôles clôturent le ticket.
