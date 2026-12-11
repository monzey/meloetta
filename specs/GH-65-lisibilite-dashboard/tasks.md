# Tâches GH-65 — Lisibilité du tableau de bord

## Phase 1 — Préparation

- [X] T001 Installer les dépendances verrouillées de `dashboard/package-lock.json` et exécuter les tests existants.

## Phase 2 — Fondations

- [X] T002 Confirmer les données d’affichage dans `src/dashboard.rs` et la couverture des fichiers générés dans `.gitignore`.

## Phase 3 — US1, formats lisibles et valeurs exactes (P1)

Validation indépendante — exécuter les cas de seuil, d’horloge et d’absence dans les tests de formatage.

- [X] T003 [P] [US1] Écrire les tests des formats dans `dashboard/src/format.test.js`, dont un « compteur de tokens […] entier non négatif ou absent » et des secondes comportant une fraction (FR-001–003, SC-001).
- [X] T004 [US1] Implémenter les formats dans `dashboard/src/format.js` et les intégrer dans `dashboard/src/Metrics.jsx`, `dashboard/src/TicketStatus.jsx`, `dashboard/src/App.jsx` et `dashboard/src/TicketDetail.jsx`, avec les valeurs complètes et le nombre de tours accordé (FR-001–003).

## Phase 4 — US2, synthèse et proportions (P2)

Validation indépendante — rendre un instantané dont les compteurs d’entrée, de sortie et de total diffèrent.

- [X] T005 [US2] Étendre le rendu de test dans `dashboard/src/metrics.test.js` aux proportions, compteurs, valeurs exactes et zéros (FR-004–005, SC-002).
- [X] T006 [US2] Afficher la synthèse dans `dashboard/src/App.jsx`, les répartitions et la part du total déclaré dans `dashboard/src/Metrics.jsx`, et leurs styles dans `dashboard/src/style.css` (FR-004–005, FR-008).

## Phase 5 — US3, cartes, états et détail Git (P3)

Validation indépendante — rendre les cartes et le panneau d’un ticket avec CI, activité et statistiques Git.

- [X] T007 [US3] Étendre les assertions dans `dashboard/src/detail.test.js` aux statuts, liens, Git et activité. Un fichier Git conserve « le zéro affiché historiquement si l’autre côté est renseigné » (FR-006–008, SC-003).
- [X] T008 [US3] Structurer les cartes et le panneau dans `dashboard/src/App.jsx`, `dashboard/src/TicketDetail.jsx` et `dashboard/src/TicketStatus.jsx`. Styliser les badges, la pastille et les barres Git dans `dashboard/src/style.css` (FR-006–008).

## Phase 6 — Vérification transversale

- [X] T009 Contrôler les scénarios, le rendu responsive et les contrastes suivant `specs/GH-65-lisibilite-dashboard/quickstart.md` (FR-008, SC-003).
- [X] T010 Vérifier les tests Node, le build et la suite Cargo ciblée de `specs/GH-65-lisibilite-dashboard/quickstart.md`, puis relire le diff.

## Dépendances

T001 et T002 précèdent l’implémentation. US1 constitue le premier incrément. US2 et US3 réutilisent ses formats. Leurs tests peuvent être préparés dans des fichiers distincts, puis leurs intégrations dans App et CSS se font successivement. US2 se vérifie sans ouvrir le panneau, US3 indépendamment des métriques de consommation.
