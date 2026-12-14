# Tâches — Version de Meloetta (GH-96)

**Entrées** — [Spécification](spec.md), [plan](plan.md) et [contrat](contracts/version.md)

## Phase 1 — Préparation

- [X] T001 Vérifier les entrées CLI, la sélection des sources de `package.nix`, les exclusions de `.gitignore` et le workflow `.github/workflows/release.yml`.

## Phase 2 — Fondations

La CLI et la release réutilisent le projet Cargo et le script `build.rs` existants.

## Phase 3 — US1 — Identifier le binaire installé (P1)

**Test indépendant** — Les deux alias renvoient le code zéro, une seule ligne sur stdout et
aucune sortie d’erreur dans un dossier vide sans jeton.

- [X] T002 [P] [US1] Couvrir les alias, l’aide et la compatibilité des valeurs d’options et de `agent-tool` dans `tests/cli.rs` (FR-001, FR-004, FR-005, SC-001, SC-003).
- [X] T003 [P] [US1] Couvrir dans `tests/build_version.rs` les règles « Retirer un seul `v` initial. » et « S’applique si la valeur explicite est absente ou vide après retrait du préfixe. » (FR-002, SC-002).
- [X] T004 [US1] Résoudre la version dans `src/build_version.rs` et l’embarquer via `build.rs`, avec invalidation Cargo si la variable change (FR-002, SC-002).
- [X] T005 [US1] Gérer l’action de version et la documenter dans l’aide de `src/main.rs`, avant l’initialisation du service (FR-001, FR-004, FR-005, SC-001, SC-003).
- [X] T006 [P] [US1] Utiliser `--version` dans la vérification d’installation de `README.md` et préciser la sortie attendue pour une release (FR-004, SC-003).

## Phase 4 — US2 — Vérifier la version d’une release (P2)

**Test indépendant** — Pour un tag `vX.Y.Z`, le binaire extrait affiche `meloetta X.Y.Z`.
La vérification échoue quand la sortie diffère.

- [X] T007 [US2] Transmettre le tag au build statique et contrôler la version du binaire extrait dans `.github/workflows/release.yml` (FR-003, SC-002).

## Phase 5 — Validation

- [X] T008 Exécuter la sélection Cargo et les builds de version de `specs/GH-96-cli-release-version/quickstart.md`, puis contrôler le workflow et le diff selon `specs/GH-96-cli-release-version/plan.md` (SC-001, SC-002, SC-003).

## Dépendances et stratégie

Le premier incrément livre l’interrogation locale du binaire et la documentation. T002 et
T003 touchent des fichiers distincts et précèdent le code correspondant. T006 est indépendant
des modifications du parseur. US2 réutilise la version embarquée par US1. T008 valide les
deux parcours après T007.
