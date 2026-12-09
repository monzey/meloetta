# Tâches — Nettoyer les copies terminales au démarrage

**Entrée** — [Spécification](spec.md), [plan](plan.md), [contrat](contracts/github-state-list.md).

## Phase 1 — Préparation

- [X] T001 Vérifier que `.specify/feature.json` cible cet ensemble de documents et que `.gitignore` couvre les sorties locales de Cargo et devenv.

## Phase 2 — Contrat commun

- [X] T002 Ajouter dans `tests/github_contract.rs` les cas de liste fermée paginée sans pull requests, de liste vide sans requête et de conservation de l’atomicité si une page échoue. Conserver la couverture des listes ouvertes et des erreurs existantes.
- [X] T003 Exposer dans `src/tracker.rs` la lecture par états et réutiliser la pagination et la normalisation dans `src/adapters/github.rs`. Câbler les états actifs dans `src/orchestrator.rs` et adapter les doubles dans `tests/orchestration.rs` et `src/adapters/github/publish/tests.rs`.

## Phase 3 — US1 Nettoyer les copies des tickets fermés (P1)

**Test indépendant** — Démarrer avec des copies préexistantes et vérifier les résultats dès le premier lancement.

- [X] T004 [US1] Ajouter dans `tests/orchestration.rs` un démarrage avec une copie terminale sans label, une copie ouverte, un ticket terminal sans copie et une copie dont le propriétaire ne correspond pas. Vérifier la suppression, la conservation, l’avertissement pour la copie refusée et le premier lancement (FR-001, FR-002, SC-001).
- [X] T005 [US1] Dans `src/orchestrator.rs`, lire les tickets des états terminaux avant le premier sondage, confirmer leur état et appeler le nettoyage existant par ticket (FR-001, FR-002).

## Phase 4 — US2 Démarrer malgré un échec de lecture (P1)

**Test indépendant** — Simuler l’échec de la liste terminale et vérifier que le sondage des tickets ouverts réussit.

- [X] T006 [US2] Ajouter dans `tests/orchestration.rs` un échec de la liste terminale avec copie préexistante et vérifier l’avertissement, sa conservation et le premier lancement (FR-003, SC-002).
- [X] T007 [US2] Signaler une erreur de liste terminale dans `src/orchestrator.rs` et poursuivre le démarrage (FR-003).

## Phase 5 — Validation

- [X] T008 Exécuter les contrôles de `specs/010-cleanup-terminal-workspaces/quickstart.md` et relire le diff selon les critères du ticket.

## Dépendances et livraison

Vérifier le ciblage avant les modifications. Écrire les tests du contrat avant de modifier la lecture partagée, puis les tests de démarrage avant de la câbler. Les deux scénarios de démarrage partagent le même point d’entrée et se vérifient indépendamment. Les modifications d’un même fichier se font en série. Livrer les deux scénarios ensemble.
