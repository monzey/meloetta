# Tâches — Reprendre un ticket après épuisement d’un quota

## Préparation

- [X] T001 Vérifier la base intégrant GH-26 et GH-29, la checklist et les commandes de `specs/014-agent-quota-failover/quickstart.md`.

## Fondations

- [X] T002 Tester la compatibilité à un seul agent, l’ordre et le rejet des noms et doublons dans `tests/workflow.rs`.
- [X] T003 Ajouter `agent.fallback` dans `src/workflow.rs` et assembler les agents dans `src/main.rs`. « `agent.fallback` est une liste ordonnée d’agents distincts, qui exclut le premier. Une liste omise ou vide correspond à un seul agent. »

## US1 — Poursuivre la tentative dans la même copie

**Test indépendant** — Le secours voit les modifications en cours et HEAD de la tentative interrompue.

- [X] T004 [P] [US1] Tester les signaux explicites et les erreurs ordinaires dans les adaptateurs et `tests/codex_contract.rs`, `tests/antigravity_contract.rs`.
- [X] T005 [P] [US1] Tester l’arrêt avant la reprise et la conservation des modifications et commits dans `tests/orchestration.rs`.
- [X] T006 [US1] Introduire le résultat de quota dans `src/agent.rs` et interpréter les erreurs et échéances dans `src/adapters/codex.rs` et `src/adapters/antigravity.rs`.
- [X] T007 [US1] Redonner le créneau de la tentative précédente au premier agent disponible dans `src/orchestrator.rs` et conserver la copie.

## US2 — Attendre la prochaine disponibilité

**Test indépendant** — Le ticket reste en file jusqu’à la première échéance compatible.

- [X] T008 [US2] Tester les échéances, le délai de vérification, les différents tickets et les données de suivi dans `tests/orchestration.rs`.
- [X] T009 [US2] Gérer une suspension par agent, le réveil et la réconciliation dans `src/orchestrator.rs`. « L’échéance future annoncée prime. Sans échéance future exploitable, appliquer le délai de relance initial de 10 secondes, borné par le maximum configuré. »
- [X] T010 [US2] Afficher agent, motif et échéance dans `src/dashboard.rs` et `dashboard/src/App.svelte`.

## US3 — Poursuivre la publication et la revue

**Test indépendant** — Une reprise réutilise le brouillon, attend la CI et aboutit à une seule PR prête.

- [X] T011 [P] [US3] Tester la reprise de l’étape de publication avec un agent compatible et la réutilisation de la PR avec CI dans `tests/orchestration.rs` et `src/adapters/github/publish/tests.rs`.
- [X] T012 [US3] Reprendre la publication après remise des modifications si le workflow la requiert et réutiliser les outils existants dans `src/orchestrator.rs`, `src/main.rs` et `src/agent.rs`.

## Validation et documentation

- [X] T013 Décrire les préférences et la reprise de quota dans `README.md` et les sections locales de `SPEC.md`.
- [X] T014 Exécuter les contrôles du guide `specs/014-agent-quota-failover/quickstart.md` et relire le diff.

## Dépendances et livraison

Les fondations précèdent les scénarios. US1 pose la reprise minimale. US2 complète l’ordonnancement et le suivi. US3 réutilise la reprise et les outils GitHub existants. Les tests de protocole et d’ordonnancement de US1 peuvent être préparés ensemble. Le test de récupération de PR de US3 peut être préparé à côté du test d’ordonnancement tant que leurs fichiers sont distincts.
