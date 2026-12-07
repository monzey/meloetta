---
description: "Tâches d’implémentation du MVP d’orchestration de Meloetta"
---

# Tâches du MVP d’orchestration de Meloetta

**Entrées** — [Spécification](spec.md), [plan](plan.md), [recherche](research.md),
[modèle de données](data-model.md), [configuration](contracts/configuration.md),
[intégrations](contracts/integrations.md) et [recette](quickstart.md).

**Convention** — Les chemins des tâches sont relatifs à la racine du dépôt. `[P]` indique
des travaux réalisables en parallèle après leurs prérequis. Les scénarios exigent des tests
automatisés. Écrire les assertions avant les comportements correspondants.

## Phase 1 — Initialisation

- [X] T001 [P] Déclarer Rust stable édition 2024 via nixpkgs, Cargo, rustfmt, Clippy, Git et Bash dans `devenv.nix`, `devenv.yaml` et verrouiller les entrées dans `devenv.lock`.
- [X] T002 [P] Créer la crate binaire et bibliothèque, déclarer les dépendances prévues par le plan et les fonctionnalités Tokio de test dans `Cargo.toml`, `src/lib.rs` et `src/main.rs`.
- [X] T003 Générer `Cargo.lock` depuis le shell devenv et vérifier `cargo check --locked` pour `Cargo.toml`.

## Phase 2 — Fondations

- [X] T004 [P] Définir les interfaces et types de tickets et de sessions dans `src/tracker.rs` et `src/agent.rs`. Appliquer « ID, identifiant, titre et état non vides. Étiquettes normalisées. » Utiliser des dates RFC 3339 ou absentes, une priorité entière ou absente et les champs nullables ou collections normalisés de Symphony §4.1.1. Distinguer ticket trouvé, absence confirmée et erreur de lecture. Associer chaque événement d’agent à une clé de tentative.
- [X] T005 [P] Tester puis implémenter dans `src/workflow.rs` la résolution du chemin, la séparation du front matter et du prompt, les configurations invalide et hors profil, les valeurs par défaut, la résolution du jeton et le rendu strict avec `issue` et `attempt`. Appliquer « Valider au démarrage. Comparer les états normalisés. Le mode, les états actifs et terminaux et la racine d’espace sont vérifiés avant tout lancement. » Couvrir FR-001 et la partie workflow de FR-005.
- [X] T006 Après T004–T005, définir l’état partagé et ses transitions de base dans `src/orchestrator.rs` et exposer les modules dans `src/lib.rs`. Appliquer « Une tentative réserve le créneau dès la préparation. Les événements d’une tentative remplacée sont ignorés. » Associer la tentative au ticket, à son espace, à son numéro et à un identifiant de session optionnel.

## Phase 3 — US1 · Lancer une session depuis un ticket (P1)

**But** — Préparer le code du dépôt et démarrer une seule session pour un ticket éligible.
**Test indépendant** — Fournir deux tickets éligibles de priorités différentes et un ticket exclu.
Vérifier sur trois lectures le premier lancement, le créneau unique, le prompt et le clone dédié.

- [X] T007 [P] [US1] Écrire le scénario de sélection, de déduplication et de lancement avec gestionnaire et agent simulés dans `tests/orchestration.rs`. Vérifier la présence de la description du ticket dans le prompt et le rendu sans description, la copie préparée et l’absence de lancement si la configuration échoue.
- [X] T008 [P] [US1] Écrire les tests de contrat dans `tests/github_contract.rs` pour la pagination, l’exclusion des pull requests, la normalisation, la lecture ciblée incomplète ou ambiguë et la limitation de débit. Utiliser des réponses locales.
- [X] T009 [P] [US1] Écrire les tests de contrat avec un faux app-server et des messages conformes au schéma ciblé dans `tests/codex_contract.rs` et `tests/fixtures/fake_app_server.sh`. Vérifier initialisation, démarrage du thread et du tour, cwd, résultat, délais et rejet des demandes interactives. Vérifier l’absence du secret de suivi dans l’environnement et le prompt.
- [X] T010 [P] [US1] Tester puis implémenter la préparation dans `src/workspace.rs`. Appliquer « Un seul espace prêt par ticket. Le chemin doit rester sous la racine réelle. Un clone partiel n’est jamais considéré prêt. » Dériver la clé stable avec SHA-256 si la normalisation modifie l’identifiant, refuser les liens symboliques, cloner le commit source sans partage d’objets dans un répertoire temporaire privé et publier la copie par renommage. Couvrir les collisions et les échecs de clone sans altérer la source.
- [X] T011 [US1] Après T007 et T010, implémenter dans `src/orchestrator.rs` la lecture initiale puis périodique, la sélection, la réservation et la préparation suivie du lancement. Appliquer « Trier par priorité 1–4, ancienneté, identifiant. Les dates absentes passent après les dates connues. » Vérifier FR-002 à FR-005 avec les doubles avant de raccorder les intégrations.
- [X] T012 [P] [US1] Après T008 et le premier parcours simulé T011, implémenter GitHub Issues en lecture seule dans `src/adapters/github.rs`. Suivre la pagination sur la même origine, exclure les pull requests, appliquer le routage par étiquette, conserver les identités stables et les dates, rendre la priorité absente et différencier erreurs, limites et absences confirmées. Ne pas traiter un 404 ambigu comme une fermeture.
- [X] T013 [P] [US1] Après T009 et le premier parcours simulé T011, implémenter la session Codex dans `src/adapters/codex.rs` avec transport stdio, cwd validé, corrélation des événements, limites de lecture et de tour et qualification de fin par le résultat du tour. Appliquer le profil d’accès du contrat, isoler les secrets de GitHub et fermer les processus à l’arrêt.
- [X] T014 [US1] Après T012–T013, raccorder les modules dans `src/lib.rs` et les adaptateurs, l’option `--workflow`, les diagnostics de démarrage et le journal JSON dans `src/main.rs`. Vérifier le premier lancement sous devenv avec les contrats simulés.

## Phase 4 — US2 · Reprendre après un incident (P1)

**But** — Relancer une tentative dans la même copie après vérification de l’éligibilité.
**Test indépendant** — Provoquer deux échecs et une fin normale avec une horloge contrôlée.
Vérifier les échéances, le contexte de la tentative et la conservation d’une modification témoin.

- [X] T015 [P] [US2] Ajouter dans `tests/orchestration.rs` les cas d’échec transitoire, d’échec permanent sans nouveau lancement sur trois cycles, de continuation normale, de délai plafonné, de créneau occupé et de variation de routage avant échéance. Vérifier que la relecture précède chaque relance et qu’une erreur de lecture ne lance aucune tentative.
- [X] T016 [P] [US2] Tester puis implémenter dans `src/workspace.rs` la réutilisation d’une copie publiée et validée sans réinitialisation. Après un incident, effacer uniquement le répertoire temporaire appartenant à la tentative.
- [X] T017 [US2] Après T015–T016, programmer et traiter dans `src/orchestrator.rs` les relances avec horloge monotone. Appliquer « Une entrée par ticket. Une échéance arrivée impose une relecture ciblée. Le ticket reste réservé pendant l’attente. » Utiliser 1 s pour une continuation et `min(10 s × 2^(n−1), plafond)` sans débordement pour un échec. Reporter si la lecture échoue ou si le créneau est occupé, libérer la réservation si le retrait est confirmé, puis journaliser échéance et motif. Pour un échec permanent, libérer le créneau après confirmation de fin et exclure l’ID du ticket jusqu’au redémarrage.

## Phase 5 — US3 · Retirer un ticket en cours (P1)

**But** — Arrêter une session devenue inéligible et appliquer la règle de conservation de la copie.
**Test indépendant** — Rejouer le retrait terminal, le retrait non terminal et la perte de routage
sur des sessions simulées. Vérifier que le créneau reste occupé jusqu’à confirmation de fin.

- [X] T018 [P] [US3] Ajouter dans `tests/orchestration.rs` les cas de retrait terminal et non terminal, de perte de routage, d’erreur de relecture, d’arrêt différé, d’annulation de relance et de terminal confirmé par la relecture ciblée à l’échéance, avec nettoyage avant toute nouvelle tentative. Simuler aussi un échec de nettoyage, vérifier la libération du créneau pour un autre ticket, puis la rééligibilité avec nettoyage en échec et enfin réussi.
- [X] T019 [P] [US3] Tester puis implémenter le nettoyage ciblé et idempotent dans `src/workspace.rs`. Refuser les chemins hors racine et les liens symboliques et vérifier la propriété de la copie avant toute suppression. Distinguer une copie absente après vérification d’une suppression incomplète ou refusée et retourner une erreur exploitable dans ce dernier cas.
- [X] T020 [US3] Après T018–T019, relire les tickets avec tentative active par identifiant à chaque cycle et les tickets seulement en attente à leur échéance dans `src/orchestrator.rs`. Sur retrait confirmé, annuler les relances et arrêter la tentative en cours, y compris pendant la préparation. Attendre la confirmation de fin avant de libérer le créneau ou de nettoyer une copie terminale. Si le nettoyage échoue, journaliser le ticket, le chemin de la copie et le motif, puis marquer la copie comme non réutilisable en mémoire sans retenir le créneau. Si le ticket redevient éligible, retenter le nettoyage avant toute nouvelle préparation. Conserver la copie pour un retrait non terminal et maintenir la session si la relecture échoue.
- [X] T021 [US3] Raccorder SIGINT et SIGTERM dans `src/main.rs` à l’arrêt du cœur dans `src/orchestrator.rs`, puis tester dans `tests/orchestration.rs` l’interdiction de nouveaux lancements et l’attente de la confirmation de fin.

## Phase 6 — Validation transversale

- [X] T022 [P] Vérifier dans `tests/orchestration.rs` la corrélation des événements de lancement, fin, retrait et relance par ticket, tentative et session et l’absence de secrets dans les journaux. Couvrir SC-005.
- [X] T023 Depuis devenv, exécuter les contrôles de formatage, Clippy et les tests verrouillés définis dans `specs/001-orchestration-mvp/quickstart.md`. Consigner les résultats et vérifier la couverture de FR-001 à FR-010.
- [X] T024 Après T023, exécuter la recette volontaire de `specs/001-orchestration-mvp/quickstart.md` avec un dépôt, des tickets et des accès de test autorisés. Consigner la modification de la copie et l’intégrité du dépôt source, puis l’arrêt effectif d’une session active et la libération du créneau dans chacun des deux essais de retrait. Vérifier le nettoyage terminal et la conservation non terminale. Si les prérequis externes manquent, identifier la recette comme non exécutée et consigner le blocage.

## Dépendances et exécution parallèle

**Ordre des jalons** — Initialisation → fondations → US1 → US2 → US3 → validation transversale.
US2 réutilise le dispatch de US1. US3 utilise la file de US2 pour vérifier l’annulation des relances.
Les tests de chaque scénario utilisent leurs propres cas et fixtures.

- **US1** — T007, T008, T009 et T010 sont indépendantes après les fondations. Après la validation du
  parcours simulé T011, T012 et T013 peuvent avancer en parallèle avant le raccordement T014.
- **US2** — T015 et T016 peuvent avancer en parallèle après US1. T017 réunit leurs résultats.
- **US3** — T018 et T019 peuvent avancer en parallèle après US2. T020 réunit leurs résultats,
  puis T021 raccorde l’arrêt du service.
- **Validation** — T022 peut être écrit après US3 pendant la préparation de la recette réelle.
  T023 attend son intégration avant T024.

## Stratégie d’implémentation

Valider d’abord le lancement avec les doubles locaux au jalon T011, puis brancher GitHub et
Codex. Ajouter les relances et les retraits par incréments, avec une recette indépendante à chaque
phase. Le lancement sur un ticket constitue la première démonstration. La livraison du MVP couvre
les trois scénarios et les critères SC-001 à SC-005.

## Résultats de validation

T023 est validée dans devenv. Le formatage, `cargo check --locked`, Clippy avec
`-D warnings` et les 17 tests locaux sont passés. La CLI répond à `--help`.

T024 est validée le 2026-12-07 sur le dépôt privé `monzey/meloetta`, avec
Codex CLI 0.174.0 et le routage dédié `meloetta-t024`.

- [Ticket 1](https://github.com/monzey/meloetta/issues/1) — fichier témoin `Recette T024 OK`
  présent dans la copie et absent du checkout source. Copie supprimée après fermeture.
- [Ticket 2](https://github.com/monzey/meloetta/issues/2) — sous-processus Codex observé avant
  fermeture, puis disparition du sous-processus et de la copie. Le ticket suivant a démarré.
- [Ticket 3](https://github.com/monzey/meloetta/issues/3) — sous-processus Codex observé avant
  retrait de l’étiquette, puis disparu. Copie conservée et aucune reprise lors de trois
  contrôles espacés de deux secondes. Ticket fermé après constat.

Le checkout source ne contient aucun fichier témoin et son diff suivi est vide. Service arrêté
après la recette. Les constats reposent sur les états GitHub, les sous-processus et les fichiers
locaux observés. Les journaux du terminal utilisateur n’ont pas été exportés.
