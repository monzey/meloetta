# GH-129
## Préparation
- [X] T001 Comparer .meloetta/attachments aux composants de dashboard/src.
## Socle
- [X] T002 Étendre dashboard/e2e/smoke.spec.js pour les dimensions et couleurs.
## US1 — ouvrir un rang
- [X] T003 [P] [US1] Aligner cartes et synthèse de dashboard/src/Hub.jsx sur le catalogue de src/dashboard.rs.
## US2 — filtrer et paginer
- [X] T004 [US2] Compacter dashboard/src/App.jsx, Metrics.jsx et TicketStatus.jsx et vérifier le tableau. Transmettre agent, durée et plafond depuis src/orchestrator.rs à src/dashboard.rs.
## US3 — lire le détail
- [X] T005 [US3] Aligner mesures, Git et activité de dashboard/src/TicketDetail.jsx.
## US4 — lire un titre long
- [X] T006 [US4] Réordonner la vue à 390 px dans dashboard/src/style.css.
## Validation
- [X] T007 Contrôler dashboard/src/style.css, README.md, tests npm, build, Cargo et Playwright selon quickstart.md. Le Playwright local n’a pas pu télécharger Chromium (403). La suite e2e reste dans `nix.yml`.
## Ordre
Après T002, le hub peut avancer en parallèle des opérations. Valider chaque écran en commençant par le hub puis intégrer les styles communs avant T007.
