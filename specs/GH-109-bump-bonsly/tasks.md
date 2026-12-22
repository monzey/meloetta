# GH-109 — Proposition Bonsly

## Phase 1 — Préparation
- [X] T001 Vérifier les SHA réutilisables de .github/workflows/nix.yml.

## Phase 2 — Socle
- [X] T002 Préparer un faux Nix dans tests/test_bump_bonsly.py.

## Phase 3 — US1 (P1, MVP)
Tester une nouvelle version et le refus de tout changement collatéral.
- [X] T003 [US1] Couvrir référence, verrou et erreurs dans tests/test_bump_bonsly.py.
- [X] T004 [US1] Épingler Meloetta sur refs/tags et contrôler sa fermeture sans modifier les autres entrées racine dans .github/scripts/bump-bonsly.py.
- [X] T005 [US1] Relier push, accès et PR sans fusion dans .github/workflows/bump-bonsly.yml.

## Phase 4 — US2 (P2)
Vérifier la relance sans doublon et le rejet des tags invalides.
- [X] T006 [US2] Tester la reprise dans tests/test_bump_bonsly.py et ajouter le dispatch dans .github/workflows/bump-bonsly.yml.
- [X] T007 [P] [US2] Décrire accès, déclencheurs et reprise dans README.md.

## Phase 5 — Revue
- [X] T008 Exécuter tests/test_bump_bonsly.py et la sélection Cargo sans socket, relire .github/workflows/bump-bonsly.yml.

## Dépendances et stratégie
Socle puis US1 séquentielle avant US2. T007 peut accompagner T006.
Terminer par T008 avant publication.
