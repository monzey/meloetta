# Tâches — Chemin de workflow positionnel (GH-34)

## Phase 1 — Préparation

- [X] T001 Vérifier les règles de sélection et de démarrage dans `SPEC.md` et leurs points d’entrée dans `src/main.rs` et `src/workflow.rs` (FR-001 à FR-005).

## Phase 2 — Fondations

- [X] T002 Préparer les fixtures du binaire dans `tests/cli.rs` avec des workflows temporaires qui s’arrêtent avant l’ouverture d’un port ou l’accès au suivi (SC-001, SC-002).

## Phase 3 — US1 Sélectionner un workflow au lancement

**Test indépendant** — Comparer la sélection positionnelle, nommée et par défaut avec des fichiers distincts. Vérifier le port retenu pour les deux ordres.

- [X] T003 [P] [US1] Couvrir dans `tests/cli.rs` le choix par défaut et la lecture d’un chemin relatif ou absolu, avec les deux formes et les deux ordres de `--port` (FR-001 à FR-003, SC-001).
- [X] T004 [P] [US1] Vérifier dans `src/main.rs` que le port CLI de 0, un entier valide entre 0 et 65535 inclus, prime sur le workflow (FR-003).
- [X] T005 [US1] Accepter dans `src/main.rs` un seul chemin natif reçu par argument positionnel ou par `--workflow`, avec `WORKFLOW.md` par défaut, et un port CLI facultatif entre 0 et 65535 inclus (FR-001 à FR-003).

## Phase 4 — US2 Corriger un lancement invalide

**Test indépendant** — Appeler le binaire avec des choix incompatibles ou un fichier absent puis vérifier les diagnostics. Consulter l’aide sans fichier de workflow.

- [X] T006 [US2] Tester dans `tests/cli.rs` les deux formes de chemins multiples, les conflits mixtes dans les deux ordres, les trois modes de sélection d’un fichier absent et l’aide (FR-004 à FR-006, SC-002, SC-003).
- [X] T007 [US2] Signaler les chemins multiples et les conflits de syntaxe dans `src/main.rs`, présenter les formes d’appel dans l’aide et nommer le fichier illisible dans `src/workflow.rs` (FR-004 à FR-006).
- [X] T008 [P] [US2] Documenter dans `README.md` le chemin par défaut, les deux formes exclusives et la combinaison avec `--port` (FR-006, SC-003).

## Phase 5 — Validation

- [X] T009 Comparer le diff à `specs/GH-34-positional-workflow-path/contracts/cli.md` et exécuter les vérifications de `specs/GH-34-positional-workflow-path/quickstart.md` (SC-001 à SC-003).

## Dépendances et livraison

T001 et T002 préparent les tests. T003 et T004 peuvent être rédigées en parallèle,
puis T005 livre US1. T006 peut être préparée avec les tests d’US1 en coordonnant les
éditions de `tests/cli.rs`. T007 et T008 complètent US2 sur des fichiers distincts.
T009 vérifie les deux parcours avec les mêmes commandes.
