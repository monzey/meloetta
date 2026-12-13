# Tâches — Persistance de l’observabilité

## Phase 1 — Préparation

- [X] T001 Vérifier les cibles locales de `quickstart.md` et les exclusions de `.gitignore`.

## Phase 2 — Stockage et cloisonnement

- [X] T002 Tester le remplacement du fichier et le rejet d’un instantané absent, illisible, corrompu, incompatible ou hors périmètre dans `src/orchestrator/observability.rs`.
- [X] T003 Partager le remplacement atomique avec `src/orchestrator/recovery.rs`. Écrire un instantané dont `version` vaut 1 et dont `scope` est une empreinte SHA-256 du workflow et du dépôt, dans `src/orchestrator/observability.rs`.

## Phase 3 — US1, cumuls restaurés

- [X] T004 [US1] Tester les quatre cumuls globaux et par agent avant et après redémarrage, puis une nouvelle tentative via `tests/orchestration.rs`.
- [X] T005 [US1] Persister et rétablir les compteurs entiers non négatifs et une durée terminée finie et non négative dans `src/orchestrator/observability.rs` et `src/orchestrator.rs`.

## Phase 4 — US2, résultats récents

- [X] T006 [US2] Tester la déduplication, la borne, le filtrage des données et la restauration de revue/CI sans serveur via `src/dashboard.rs` et `tests/orchestration.rs`.
- [X] T007 [US2] Enregistrer au plus 50 tickets uniques, du résultat le plus récent au plus ancien, avec dernier événement, dernier résultat et revue/CI facultative, sans diagnostic libre, dans `src/dashboard.rs` et `src/orchestrator.rs`.

## Phase 5 — US3, reprise indépendante

- [X] T008 [US3] Tester la restauration du quota et de la relance malgré les cinq défaillances d’observabilité et le changement de dépôt via `tests/orchestration.rs`.
- [X] T009 [US3] Rétablir un état vide et produire les avertissements de lecture et d’écriture dans `src/orchestrator/observability.rs`. Sélectionner le périmètre courant au démarrage et au rechargement dans `src/orchestrator.rs`.

## Phase finale — Documentation et revue

- [X] T010 [P] Documenter les cumuls, la borne, le stockage et la reprise dans `SPEC.md` et `README.md`.
- [X] T011 Relire les critères de `spec.md` et exécuter les vérifications de `quickstart.md`.

## Dépendances et validation

T001 précède le stockage T002–T003. Les tests de chaque scénario précèdent
son intégration. US1 valide les compteurs, US2 l’historique et US3 les
défaillances avec reprise critique. T010 peut avancer en parallèle des
tests. T011 vérifie l’ensemble. Le premier incrément livre US1.
