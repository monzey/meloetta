# Tâches — Publier une pull request

**Entrées** [Spécification](spec.md), [plan](plan.md), [contrat](contracts/github-publish.md) et [guide de validation](quickstart.md).

## Phase 1 — Préparation

- [X] T001 Vérifier la copie, les prérequis locaux et l'exécution Cargo décrite dans `specs/004-publish-pull-request/quickstart.md`.

## Phase 2 — Fondations

- [X] T002 Transmettre le ticket normalisé avec la copie à l'agent et vérifier le routage existant dans `src/agent.rs`, `src/orchestrator.rs` et `tests/codex_contract.rs`.

## Phase 3 — US1, passer en revue

Vérification indépendante. Un faux app-server peut terminer un tour sans effet ou publier pour le ticket actif.

- [X] T003 [P] [US1] Écrire le faux app-server, le faux transport REST sans réseau et les tests nominal et sans appel dans `tests/fixtures/fake_publish_app_server.sh` et `src/adapters/github/publish/tests.rs`.
- [X] T004 [P] [US1] Tester l'activation dans le prompt et le cycle après une remise explicite dans `tests/workflow.rs` et `tests/orchestration.rs`.
- [X] T005 [US1] Implémenter l'activation opt-in, la base Git valide hors de `meloetta/`, l'accès distinct et le prompt conditionnel dans `src/workflow.rs`, `src/main.rs` et `WORKFLOW.md`.
- [X] T006 [US1] Implémenter la déclaration et la réponse structurée du protocole, l'écriture Git locale et le résultat générique de handoff dans `src/adapters/codex.rs`, `src/agent.rs` et `src/orchestrator.rs`.
- [X] T007 [US1] Implémenter le contrat fermé, le SHA-1 complet (40 chiffres hexadécimaux minuscules) du HEAD, `summary` et `checks` non blancs d'au plus 4000 caractères chacun, le numéro positif cohérent et la publication depuis le dépôt isolé dans `src/adapters/github/publish.rs` et `src/adapters/github.rs`.

## Phase 4 — US2, reprendre une publication

Vérification indépendante. Une erreur de création après le push préserve le commit. Les demandes ultérieures retrouvent la branche et le lien.

- [X] T008 [US2] Écrire les tests de reprise après push et de récupération d'une PR déjà créée dans `src/adapters/github/publish/tests.rs`.
- [X] T009 [US2] Retrouver la PR ouverte à périmètre identique, refuser une PR vers une autre base avant push et normaliser les erreurs par étape dans `src/adapters/github/publish.rs`.

## Phase 5 — US3, vérifier le périmètre

Vérification indépendante. Des appels et des réponses hors périmètre ne produisent aucune écriture.

- [X] T010 [US3] Écrire les tests des appels hors contexte, destinations hors périmètre et accès absents des échanges dans `src/adapters/github/publish/tests.rs` et `tests/fixtures/fake_publish_app_server.sh`.
- [X] T011 [US3] Faire respecter les bornes du thread et du tour, vérifier le dépôt, la base et la tête avant écriture et garantir des résultats et journaux sans accès dans `src/adapters/codex.rs` et `src/adapters/github/publish.rs`.

## Phase finale — Documentation et validation

- [X] T012 Documenter la configuration, les accès, la reprise et la revue dans `README.md`. Vérifier le diff et rendre compte des contrôles exécutés et bloqués à partir de `specs/004-publish-pull-request/quickstart.md`.

- [X] T013 Vérifier qu'une publication réussie arrête la session après le tour courant et reste une remise en revue si l'app-server ferme son entrée avant la réponse. Couvrir ces cas dans `src/adapters/github/publish/tests.rs` et `tests/fixtures/fake_publish_app_server.sh`, puis enregistrer la remise avant d'envoyer la réponse dans `src/adapters/codex.rs`.

- [X] T014 Couvrir la réutilisation d'une PR avec un nouveau SHA, la reprise après une erreur `update_pr`, la conservation des notes de revue et l'absence de mise à jour redondante dans `src/adapters/github/publish/tests.rs`.
- [X] T015 Actualiser la section gérée de la PR après le push en préservant les notes de revue. Vérifier la réponse GitHub et documenter la reprise dans `src/adapters/github/publish.rs` et `README.md`.
- [X] T016 Couvrir dans `src/adapters/github/publish/tests.rs` la reprise après un échec puis le refus après une remise confirmée dans un même tour. Refuser toute nouvelle écriture après la remise dans `src/adapters/codex.rs` et documenter cette borne dans `specs/004-publish-pull-request/contracts/github-publish.md`.
- [X] T017 Ajouter l'identifiant lisible du ticket aux journaux de publication pour satisfaire Symphony §13.1. Vérifier le contexte journalisé avec des accès factices dans `src/adapters/github/publish.rs` et `src/adapters/github/publish/tests.rs`.
- [X] T018 Couvrir dans `src/adapters/github/publish/tests.rs` une note ajoutée pendant le push et une PR qui a changé de base depuis la lecture initiale.
- [X] T019 Relire la PR réutilisée après le push, contrôler son périmètre avant toute actualisation et intégrer les notes présentes à la relecture dans `src/adapters/github/publish.rs`.
- [X] T020 Couvrir les réponses GitHub qui présentent un autre SHA à la création, à la relecture ou à l'actualisation dans `src/adapters/github/publish/tests.rs`.
- [X] T021 Exiger que la tête de la PR corresponde au SHA validé avant d'actualiser la description ou de confirmer la remise dans `src/adapters/github/publish.rs`. Documenter les résultats attendus dans `specs/004-publish-pull-request/contracts/github-publish.md` et `specs/004-publish-pull-request/quickstart.md`.
- [X] T022 Couvrir et refuser comme base la racine `meloetta` de l'espace réservé dans `src/adapters/github/publish/tests.rs` et `src/adapters/github/publish.rs`. Documenter la règle de configuration dans `README.md` et `specs/004-publish-pull-request/contracts/github-publish.md`.
- [X] T023 Couvrir la relecture d'une description absente, de type invalide ou explicitement `null` dans `src/adapters/github/publish/tests.rs`. Refuser l'actualisation si le champ `body` ne fournit ni chaîne ni valeur explicitement `null` dans `src/adapters/github/publish.rs`.
- [X] T024 Couvrir la sortie 127 de l'app-server après confirmation de la PR dans `tests/fixtures/fake_publish_app_server.sh` et `src/adapters/github/publish/tests.rs`. Préserver la remise confirmée hors annulation dans `src/adapters/codex.rs`.

## Dépendances et stratégie

Le socle suit la préparation. Les tests de T003 et T004 touchent des fichiers distincts et peuvent être préparés ensemble. T005–T007 livrent le premier parcours vérifiable. Les phases US2 et US3 enrichissent ce parcours et valident la réutilisation et les refus chacune avec leurs propres scénarios. T012 compare l'ensemble au contrat. T013 complète les contrôles du passage en revue avant remise. T014 précède T015 et couvre la reprise de l'actualisation avec la même PR. T016 vérifie que le même tour peut reprendre après un échec puis se termine sans écriture supplémentaire après la remise.

T018 reproduit un changement de la PR entre la recherche initiale et le push avant que T019 ne vérifie de nouveau le périmètre et la description.
T020 précède T021 et reproduit une divergence entre le SHA poussé et celui de la PR.
T022 vérifie le rejet d'une base qui empêcherait la création d'une branche dédiée.
T023 étend la validation de la relecture après T019 et T021. T024 complète T013 avec le code de sortie de l'app-server.
