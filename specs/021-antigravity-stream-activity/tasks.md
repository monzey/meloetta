# Tâches — Activité Antigravity en direct

## Phase 1 — Préparation

- [X] T001 Vérifier la cible Spec Kit, le checkout et les conventions de validation dans `.specify/feature.json` et `specs/021-antigravity-stream-activity/quickstart.md`.

## Phase 2 — Prérequis communs

- [X] T002 Vérifier la propagation et les limites des événements existants dans `src/agent.rs`, `src/orchestrator.rs` et `src/dashboard.rs`.

## Phase 3 — US1 Lire les réponses au fil du tour (P1)

Le scénario d’au moins 50 fragments doit observer un aperçu pendant la réponse,
un seul message par étape close et le compte rendu du résultat en dernier.

- [X] T003 [US1] Ajouter les trames entrelacées, la réponse en un seul DONE, les cas de bornage, le secret fragmenté et les replis historiques dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs` (FR-001, FR-002, FR-004, SC-001).
- [X] T004 [US1] Agréger et émettre les réponses dans `src/adapters/antigravity.rs` avec un préfixe UTF-8 d’au plus 16 Kio de texte brut par réponse, au plus 50 réponses simultanées et des aperçus assainis sans étape supplémentaire (FR-001, FR-004).
- [X] T005 [US1] Prioriser la réponse du résultat et préserver les replis dans `src/adapters/antigravity.rs` (FR-002).

## Phase 4 — US2 Identifier les outils et délégations (P2)

Le scénario d’outils doit produire les catégories attendues avec des libellés
sûrs et aucune étape technique parasite.

- [X] T006 [US2] Tester outils incomplets, paramètres, délégation, absence de fuite et trames techniques dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs` (FR-003 à FR-005, SC-002, SC-003).
- [X] T007 [US2] Normaliser le nom de repli, les paramètres et les délégations puis filtrer les trames techniques dans `src/adapters/antigravity.rs` (FR-003 à FR-005).

## Phase 5 — US3 Comprendre les différences de réflexion (P3)

Le compteur seul ne crée aucune entrée et les étapes explicites restent affichables.

- [X] T008 [P] [US3] Couvrir le compteur seul et les types explicites dans `tests/fixtures/fake_antigravity.sh` et `tests/antigravity_contract.rs` (FR-006, SC-003).
- [X] T009 [P] [US3] Documenter la granularité native de la réflexion et les comptes rendus en cours de tour dans `README.md` et `specs/018-dashboard-activity-git-detail/contracts/dashboard.md` (FR-002, FR-006).

## Phase finale — Validation

- [X] T010 Vérifier l’ensemble des comportements, le formatage et la suite Cargo selon `specs/021-antigravity-stream-activity/quickstart.md`, puis relire le diff contre le ticket.

## Dépendances et livraison

T001 et T002 précèdent les histoires. Pour chaque changement, ajouter les
scénarios avant d’éditer l’adaptateur. Les histoires restent testables séparément.
Exécuter en série les tâches qui touchent les mêmes fichiers. La documentation
T009 et les tests T008 portent sur des fichiers distincts. Le premier incrément
est US1, suivi des outils et de l’explication de la réflexion.
