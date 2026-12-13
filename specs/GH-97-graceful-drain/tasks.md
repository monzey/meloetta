# Tâches — Arrêt progressif

## Préparation

- [X] T001 Vérifier les règles des signaux, de la planification et du tableau de bord dans `SPEC.md` et le périmètre des tests locaux dans `.github/workflows/nix.yml`.

## Fondations

- [X] T002 Définir la demande monotone et le branchement des deux voies de commande dans `src/orchestrator.rs`, `src/main.rs` et `src/dashboard.rs`.

## US1 — Demander un arrêt progressif depuis le système

Test indépendant : observer la sortie au repos, puis conserver les relances après la fin des tentatives actives.

- [X] T003 [US1] Ajouter les tests du signal, de l’absence de lancement, de la relance échue et du dernier tour dans `tests/github_contract.rs` (CI), `tests/orchestration.rs` et `tests/codex_contract.rs`.
- [X] T004 [US1] Suspendre les lancements et les relances, conserver les résultats et sauvegarder avant la sortie dans `src/orchestrator.rs`. Relier `SIGUSR1` dans `src/main.rs`.
- [X] T005 [US1] Distinguer une fin de session réussie de la permission de continuer dans `src/agent.rs` et `src/adapters/{codex,antigravity,claude,grok}.rs`, puis adapter les tests du canal.

## US2 — Gérer une tentative bloquée ou retirée

Test indépendant : forcer l’arrêt, laisser expirer le délai d’inactivité et retirer un ticket pendant le drain.

- [X] T006 [US2] Couvrir l’arrêt immédiat, la reprise, l’inactivité et le retrait dans `tests/orchestration.rs`.
- [X] T007 [US2] Maintenir les chemins d’arrêt immédiat et de réconciliation pendant le drain dans `src/main.rs` et `src/orchestrator.rs`.

## US3 — Demander et suivre l’arrêt via le tableau de bord

Test indépendant : envoyer la requête au routeur en mémoire et inspecter la réponse, l’état et le flux.

- [X] T008 [US3] Couvrir les protections HTTP, les deux valeurs de `draining` et le compte dans `tests/orchestration.rs`. Vérifier la livraison du `202` à vide dans `tests/github_contract.rs` (CI).
- [X] T009 [US3] Valider `POST /api/v1/drain` et renvoyer `draining` (booléen) et `active_attempts` (entier supérieur ou égal à zéro) dans `src/dashboard.rs`.
- [X] T010 [US3] Publier la transition dans l’état, le SSE et les journaux et permettre la livraison du `202` avant la fermeture du serveur dans `src/orchestrator.rs`, `src/dashboard.rs` et `src/main.rs`.

## Documentation et validation

- [X] T011 Documenter l’exploitation et le contrat dans `README.md` et `specs/018-dashboard-activity-git-detail/contracts/dashboard.md`.
- [X] T012 Exécuter les vérifications de `specs/GH-97-graceful-drain/quickstart.md` et relire le diff selon la spécification, le plan et les tâches.

## Dépendances et livraison

T001 précède les scénarios. T002 partage la commande entre les trois parcours.
Pour les validations, les scénarios T003, T006 et T008 sont indépendants. Les
modifications de la boucle et du serveur se suivent car elles partagent les mêmes
fichiers. L’incrément natif US1 fournit la commande de maintenance. US2 la complète
avec les sorties contraintes, puis US3 l’expose sur le tableau de bord optionnel.
