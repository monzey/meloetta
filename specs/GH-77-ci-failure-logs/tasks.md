# Tâches GH-77 — Logs d’échec CI pour la revue GitHub

## Phase 1 — Préparation

- [x] T001 Vérifier les prérequis, le contexte de revue et le périmètre dans `specs/GH-77-ci-failure-logs/spec.md`.

## Phase 2 — Socle

- [x] T002 Extraire la recherche du dernier run courant et partager sa classification avec la remise dans `src/adapters/github/publish/review.rs` (FR-001).

## Phase 3 — US1, diagnostiquer l’échec du commit courant

Test indépendant. Le dernier run en échec fournit jusqu’à trois jobs et des extraits exploitables. Un run plus récent ou hors périmètre ne déclenche aucun téléchargement.

- [x] T003 [P] [US1] Tester la sélection, la priorité et les bornes UTF-8 dans `src/adapters/github/publish/tests.rs` et les tests unitaires du module `src/adapters/github/publish/review/ci_logs.rs` (FR-001 à FR-004, SC-001 et SC-004).
- [x] T004 [P] [US1] Tester le retour de revue HTTP et la redirection sans autorisation dans `tests/github_contract.rs` (FR-001 à FR-004, SC-004).
- [x] T005 [US1] Ajouter `ci` avec statut et lien, au plus trois jobs triés, leurs noms et étapes (256 octets chacun), conclusion et URL canonique dans `src/adapters/github/publish/review.rs` et `src/adapters/github/publish/review/ci_logs.rs` (FR-001, FR-002).
- [x] T006 [US1] Brancher le téléchargement indépendant avec un plafond de 2 Mio et 10 secondes par job, une redirection sans identifiants, et restituer au plus 40 lignes et 4 Kio nettoyés par job dans `src/adapters/github/publish.rs`, `src/adapters/github/publish/review/ci_logs.rs` et `src/main.rs` (FR-003, FR-004, SC-001, SC-002, SC-004).

## Phase 4 — US2, conserver les retours de revue

Test indépendant. Un refus, une expiration ou un dépassement conserve la PR, les commentaires et les jobs récupérés.

- [x] T007 [P] [US2] Tester les erreurs de CI et de liste, les refus et les corps hors limite dans `src/adapters/github/publish/tests.rs` et `tests/github_contract.rs` (FR-005, SC-002, SC-003).
- [x] T008 [US2] Marquer les diagnostics indisponibles ou partiels dans `src/adapters/github/publish/review.rs` et `src/adapters/github/publish/review/ci_logs.rs` (FR-005).

## Phase 5 — Documentation et contrôles

- [x] T009 Mettre à jour `README.md` et `specs/007-resume-pull-review/contracts/github-review.md` en reliant le complément de contrat GH-77 (FR-006).
- [x] T010 Vérifier le diff et exécuter les contrôles autorisés dans `specs/GH-77-ci-failure-logs/quickstart.md`. La CI exécute le contrat HTTP.

## Dépendances

Le socle précède US1. US2 utilise le même diagnostic et complète ses états de repli. Les tests de chaque scénario précèdent le code correspondant. Les tests HTTP et unitaires peuvent être rédigés en parallèle car leurs fichiers sont distincts. US1 fournit le diagnostic nominal, puis US2 couvre les pannes partielles avant les contrôles finaux.
