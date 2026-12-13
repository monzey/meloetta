# Tâches GH-68

## Préparation

- [x] T001 Vérifier la copie et les sections Symphony dans `SPEC.md`.

## Socle

- [x] T002 Tester puis centraliser l’expurgation avant troncature de l’extrait (au plus 500 caractères Unicode) et la joindre au résultat de tentative dans `src/agent.rs`. Relier les secrets effectifs dans `src/main.rs`.

## US1 — Journaux

- [x] T003 [US1] Tester et récupérer les diagnostics dans `src/adapters/{antigravity,codex,grok,claude}.rs` et leurs tests de contrat.
- [x] T004 [US1] Tester et ajouter le détail et le contexte de session aux journaux de fin dans `src/orchestrator.rs` et `tests/orchestration.rs`.

## US2 — Détails

- [x] T005 [US2] Tester la valeur facultative et son remplacement par chaque résultat dans `src/dashboard.rs` et l’afficher dans `dashboard/src/TicketDetail.jsx` avec `dashboard/src/detail.test.js`.

## US3 — GitHub

- [x] T006 [US3] Tester la priorité au diagnostic puis au résumé, y compris au seuil de blocage, dans `tests/orchestration.rs` et le rendu dans `src/adapters/github/publish/blocked.rs`.

## Validation

- [x] T007 Exécuter les contrôles sans socket de `quickstart.md` et relire le diff.

T002 précède l’extraction T003, puis la propagation T004. T005 et T006 partagent l’extrait de T004 et leurs tests restent indépendants. Les tests d’adaptateur peuvent être préparés par agent. La journalisation forme le premier incrément vérifiable.
