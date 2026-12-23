# Tasks — Pulse Terminal

**Ticket** : GH-125 · **Spec** : [spec.md](spec.md) · **Plan** : [plan.md](plan.md)

## Phase 1 — Setup

- [x] T001 Vérifier le dossier `specs/GH-125-pulse-terminal-dashboard/` et l’absence de dépendance UI nouvelle dans `dashboard/package.json`

## Phase 2 — Fondations

- [x] T002 Noter créneaux, dépôt, chemin et agents sur la projection dans `src/dashboard.rs` et `src/orchestrator.rs`
- [x] T003 Exposer `GET /api/v1/workflows` et servir le bundle sur `/` dans `src/dashboard.rs`, branché depuis `src/main.rs`

## Phase 3 — US1 Hub

- [x] T004 [US1] Tester le catalogue (compteurs, préfixes, secret absent, HTML) dans `src/dashboard.rs`
- [x] T005 [US1] Afficher le sélecteur d’instance dans `dashboard/src/Hub.jsx` et `dashboard/src/App.jsx`

## Phase 4 — US2 Opérations

- [x] T006 [US2] Recomposer la console deux colonnes dans `dashboard/src/App.jsx`, `dashboard/src/Metrics.jsx` et `dashboard/src/style.css`
- [x] T007 [US2] Filtrer les résultats côté client dans `dashboard/src/filters.js` sans réinitialiser le filtre au SSE

## Phase 5 — US3 Détail

- [x] T008 [US3] Aligner le tiroir, l’aperçu Git et la timeline dans `dashboard/src/TicketDetail.jsx` et `dashboard/src/TicketStatus.jsx`

## Phase 6 — US4 Actions

- [x] T009 [US4] Appeler rafraîchir et drainer avec confirmation et statut dans `dashboard/src/live.js` et `dashboard/src/App.jsx`

## Phase 7 — US5 Mobile et codage couleur

- [x] T010 [US5] Couvrir les quatre agents, les statuts et `<= 48rem` dans `dashboard/src/style.css` et `dashboard/src/labels.js`

## Phase 8 — Polish

- [x] T011 Aligner les tests Node et le smoke dans `dashboard/src/*.test.js` et `dashboard/e2e/smoke.spec.js`
- [x] T012 Documenter le catalogue et les actions dans `README.md`
- [x] T013 Lancer `npm --prefix dashboard test`, `npm --prefix dashboard run build` et la sélection Cargo locale

## Dépendances

T001 → T002 → T003 → T004. T005 dépend de T003. T006 et T008 peuvent suivre T001. T007 avant la fin de T006. T009 après T006. T010 avec T006. T011 après les vues. T012 et T013 en dernier.

## Tests indépendants

- US1 : `GET /api/v1/workflows` et rendu du hub.
- US2 : instantané SSR, filtres, compte à rebours.
- US3 : tiroir SSR (Git, timeline, relance).
- US4 : POST refresh et drain dans `live.test.js`.
- US5 : règles CSS et libellés d’agents.

## Parallélisme

T006 et T008 touchent des fichiers différents une fois les libellés de T010 posés. T004 (Rust) et T011 (Node) sont parallèles après le code.

## Stratégie

Livrer le catalogue et le hub (US1), puis la console (US2), le tiroir (US3) et les actions (US4). Le responsive accompagne le CSS unique.
