# Tâches GH-8 — Relancer les sessions Codex inactives

**Entrées** — [Spécification](spec.md), [plan](plan.md), [décisions](research.md),
[modèle](data-model.md), [contrat](contracts/configuration.md) et [recette](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier les outils et lancer la compilation des cibles Cargo selon `specs/006-retry-stalled-codex/quickstart.md`.

## Phase 2 — Fondations

Le parcours de réconciliation et les doubles de test existants servent de base à US1.

## Phase 3 — US1 Reprendre après une période d’inactivité

**Test indépendant** — Simuler l’absence et la reprise d’activité avec l’horloge de test, retenir
la confirmation d’arrêt, puis vérifier le délai et la reprise. Rejouer avec zéro et une valeur négative.

- [X] T002 [P] [US1] Tester le défaut, les valeurs signées et le refus d’une valeur non entière dans `tests/workflow.rs` (FR-001, SC-003).
- [X] T003 [P] [US1] Vérifier les événements corrélés pendant les réponses et le flux et conserver la vérification du délai de réponse dans `tests/codex_contract.rs`. Vérifier l’arrêt après publication confirmée dans `src/adapters/github/publish/tests.rs` (FR-002–FR-004).
- [X] T004 [P] [US1] Tester le dépassement strict depuis le lancement, le report sur activité de la bonne clé, la désactivation, l’attente de fin, la relance et la priorité du retrait et de la publication confirmés dans `tests/orchestration.rs` (FR-002, FR-003, SC-001–SC-003).
- [X] T005 [US1] Charger le réglage dans `src/workflow.rs` avec la contrainte du modèle « `stall_timeout_ms` est un entier signé en millisecondes, par défaut 300 000. Toute valeur inférieure ou égale à zéro désactive ce contrôle. » et renseigner le défaut dans `WORKFLOW.md` (FR-001).
- [X] T006 [US1] Ajouter l’activité avec une clé de tentative et aucun contenu du message dans `src/agent.rs`. Émettre l’activité au décodage dans `src/adapters/codex.rs`, conserver les deux délais et la priorité d’une publication confirmée (FR-002–FR-004).
- [X] T007 [US1] Maintenir l’instant de référence monotone initialisé au lancement puis remplacé à chaque activité de la même clé, appliquer le dépassement strict à chaque cycle et gérer le motif d’arrêt dans `src/orchestrator.rs`. Attendre la fin avant de programmer et de journaliser la relance `agent_stalled` (FR-002, FR-003).

## Phase 4 — Validation

- [X] T008 Exécuter les contrôles ciblés et la suite Cargo selon `specs/006-retry-stalled-codex/quickstart.md`. Relire le diff contre `specs/006-retry-stalled-codex/spec.md`, `plan.md` et `tasks.md`.

## Dépendances et stratégie

T001 précède les tests. T002 à T004 peuvent être préparées en parallèle dans leurs fichiers
respectifs à partir du contrat et du modèle. T005 à T007 concrétisent ensuite le parcours,
et T008 vérifie l’ensemble. US1 constitue le périmètre livrable.
