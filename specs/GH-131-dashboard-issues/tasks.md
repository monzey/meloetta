# GH-131
## Préparation
- [X] T001 Vérifier dashboard/package-lock.json et le parcours dashboard/e2e/smoke.spec.js.
## Fondation
- [X] T002 Tester la projection dans dashboard/src/filters.test.js et les interactions dans dashboard/e2e/smoke.spec.js.
## US1 — MVP, sélection et recherche
- [X] T003 [US1] Dans dashboard/src/filters.js produire une ligne par issue_identifier, avec état courant prioritaire sur le dernier résultat.
- [X] T004 [US1] Brancher filtres, raccourcis et sélection dans dashboard/src/App.jsx et badges dans dashboard/src/TicketStatus.jsx.
- [X] T005 [US1] Construire les onglets et vérifier le détail dans dashboard/src/TicketDetail.jsx et dashboard/src/detail.test.js.
## US2 — Annulation sans POST
- [X] T006 [US2] Dans dashboard/src/App.jsx et dashboard/src/TicketDetail.jsx confirmer chaque action pour sa cible, expiration après 3000 ms.
## US3 — Système dépliable
- [X] T007 [US3] Rendre les totaux et le tiroir dans dashboard/src/Metrics.jsx et dashboard/src/App.jsx, vérifier dashboard/src/metrics.test.js.
## Finitions
- [X] T008 Adapter dashboard/src/style.css aux deux formats et au mouvement réduit.
- [X] T009 Documenter dans docs/dashboard.md et vérifier tests, build et Cargo selon quickstart.md.
## Dépendances
Ordre numérique, validation incrémentale. En parallèle possible pour US1, US2 et US3 respectivement, rédaction des scénarios de sélection, expiration et quotas dans le guide.
