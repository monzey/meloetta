# Tâches GH-10 — Résolution de `workspace.root`

Le [plan](plan.md) et la [spécification](spec.md) définissent les deux scénarios à couvrir.

## Phase 1 — Préparation

- [X] T001 Vérifier la cible `specs/005-resolve-workspace-root/spec.md`, la checklist et l’environnement de validation dans `devenv.nix`.

## Phase 2 — Socle existant

- [X] T002 Confirmer le parcours du fichier sélectionné de `src/main.rs` à `src/workspace.rs` et relever les contrôles de chemin à conserver (FR-003).

## Phase 3 — Sélection du workflow (US1, P1)

**Test indépendant** — Lancer depuis un dossier voisin et vérifier la destination effective de la racine.

- [X] T003 [US1] Ajouter les cas du fichier par défaut, de `--workflow` relatif et absolu, et de la racine absolue dans `tests/workspace.rs`. Vérifier le chargement direct dans `tests/workflow.rs` (FR-001, SC-001).
- [X] T004 [US1] Utiliser le dossier de l’entrée de fichier sélectionnée comme base absolue d’une racine relative dans `src/workflow.rs`. Conserver les composants de la racine pour la validation (FR-001, FR-003).

## Phase 4 — Expansions des chemins (US2, P1)

**Test indépendant** — Fournir un dossier personnel et des variables de test, puis vérifier les destinations et les refus.

- [X] T005 [US2] Tester `~`, les variables absolues, relatives et valant `~`, la source locale, `workspace.root` et `workspace.source` vides, les références absentes et vides, et les refus de sécurité après expansion dans `tests/workspace.rs`. Vérifier le texte de la commande dans `tests/workflow.rs` (FR-002, FR-003, SC-002, SC-003).
- [X] T006 [US2] Appliquer l’expansion dans `src/workflow.rs` pour les deux chemins locaux requis et non vides. Une racine relative devient absolue après expansion, un chemin source relatif reste relatif au répertoire courant et une référence absente ou vide entraîne un diagnostic de configuration. Documenter les chemins dans `README.md` (FR-002, FR-003).

## Phase 5 — Revue et validation

- [X] T007 Relire le diff selon `specs/005-resolve-workspace-root/spec.md`, vérifier les contrôles de `src/workspace.rs` et exécuter la recette de `specs/005-resolve-workspace-root/quickstart.md` dans devenv si disponible. Consigner précisément tout contrôle bloqué.

## Dépendances et livraison

T001 et T002 précèdent les scénarios. Écrire et lancer les tests avant leur correction dans
chaque scénario. T005 et T006 réutilisent le montage de T003 et l’ancrage issu de T004. La
revue intervient après les deux scénarios.

Les tests de T003 dans `tests/workspace.rs` et `tests/workflow.rs` peuvent être rédigés
en parallèle. La même séparation est possible pour les deux fichiers de T005. Le premier
incrément couvre la sélection, suivi des expansions et des refus après expansion.

## Résultats de validation

- La revue confirme la couverture des critères de GH-10. `Workspaces::new` valide la racine
  après expansion et ancrage. La revue Spec Kit a précisé l’ordre des expansions et les
  références à Symphony §5.1 et §17.1. Le cas où `$VAR` vaut `~` vérifie cet ordre pour
  les deux chemins locaux.
- Une tentative précédente a vérifié que les quatre nouveaux tests échouaient sur une extraction
  de `a575ed1` compilée séparément.
- `devenv shell -- cargo test --locked --test workspace --test workflow` bloque au téléchargement
  de nixpkgs, car `github.com` ne peut pas être résolu. Les vérifications locales utilisent le
  profil devenv déjà installé avec Rust 1.99.1.
- `cargo test --offline --locked --no-fail-fast` donne 39 réussites et trois échecs de
  `tests/github_contract.rs` lors de la création du socket d’écoute TCP local
  (`Operation not permitted`). Un essai indépendant de création d’un socket TCP confirme le refus.
- La relance de toutes les autres cibles selon la [recette](quickstart.md) passe avec 39 tests,
  dont les dix tests ciblés du chargeur et des espaces. Les tests de documentation, la vérification
  du formatage et `git diff --check` passent. La suite intégrale est à exécuter dans la CI de la
  PR brouillon.
