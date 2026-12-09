# Tâches — Recharger le workflow (GH-5)

## Phase 1 — Préparation

- [X] T001 Vérifier la cible Spec Kit, la checklist et les scénarios de [quickstart.md](quickstart.md).

## Phase 2 — Socle

- [X] T002 Séparer la lecture de l’analyse et de la résolution du chemin dans `src/workflow.rs`. Conserver le contrat existant de chargement.

## Phase 3 — US1 · Appliquer une modification valide

**Test indépendant** — Appliquer le nouveau prompt, la cadence et les réglages au lancement suivant. Fermer un ticket après un changement de dépôt ou de racine pour vérifier son suivi et son nettoyage.

- [X] T003 [US1] Ajouter les tests du rechargement valide, de la cadence, du nouveau plafond de relance, du dépôt et de la copie dans `tests/orchestration.rs`.
- [X] T004 [US1] Relire le chemin, mémoriser le « dernier contenu validé » et assurer le « remplacement uniquement après validation complète » dans `src/orchestrator.rs`. Mettre à jour la cadence, garder le « dépôt et copie de la tentative » pour le suivi et le nettoyage et écarter les anciennes relances lors d’un changement de dépôt.
- [X] T005 [US1] Brancher le chargement à chaud sur la validation et la construction des intégrations du démarrage dans `src/main.rs`.

## Phase 4 — US2 · Suspendre, réconcilier et reprendre

**Test indépendant** — Observer le diagnostic et la réconciliation lors d’une erreur puis le retour du sondage et des relances, y compris si le contenu restauré est identique.

- [X] T006 [US2] Tester dans `tests/orchestration.rs` une version invalide ou absente, une validation d’intégration en échec, le diagnostic, le blocage, la réconciliation et la reprise.
- [X] T007 [US2] Tester une configuration initiale invalide au point d’entrée dans `src/main.rs`.
- [X] T008 [US2] Appliquer « aucun lancement si la lecture ou la validation échoue » dans `src/orchestrator.rs`, conserver la réconciliation et les échéances encore applicables et journaliser le diagnostic du [contrat](contracts/workflow-reload.md).

## Phase finale — Validation

- [X] T009 Comparer le résultat à [spec.md](spec.md), exécuter les vérifications de [quickstart.md](quickstart.md) et contrôler le diff.

## Dépendances et livraison

T001 précède T002. Les tests de chaque scénario précèdent sa mise en œuvre. T007 et T006 portent sur des fichiers distincts et ne dépendent pas l’un de l’autre. Le MVP couvre le rechargement valide, la suspension et la reprise. La phase finale valide les deux scénarios ensemble.
