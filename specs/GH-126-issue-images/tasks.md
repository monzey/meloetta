# Tasks: Images des tickets et des revues

**Input**: Design documents from `/specs/GH-126-issue-images/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/attachments.md, quickstart.md

**Tests**: Demandés par la spec (SC-006, SC-007) et le ticket. Chaque story a ses tests avant ou avec l’implémentation.

**Organization**: Une phase par user story après le socle commun.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Vérifier la copie, la constitution et `.specify/feature.json` pour `specs/GH-126-issue-images/`

## Phase 2: Foundational

- [X] T002 Ajouter `Attachment` (`path`, `alt`, `filename`, `status`, `media`, `reason`) et la méthode par défaut `materialize_attachments` dans `src/tracker.rs`. Contraintes du data-model : `status` vaut `available` ou `unavailable` ; `media` vaut `png`, `jpeg`, `webp`, `svg` ou vide ; `path` vide si indisponible.
- [X] T003 [P] Ajouter l’exclusion `.meloetta/` dans `.git/info/exclude` via `src/workspace.rs`, sans suivre de lien symbolique.

## Phase 3: User Story 1 — Images du ticket (Priority: P1)

**Goal**: Fichiers locaux avant l’agent, y compris asset privé, jamais pendant le polling.

**Independent Test**: Tests `--lib` d’extraction, de résolution HTML et d’écriture.

- [X] T004 [US1] Extraire les images Markdown et HTML hors code, résoudre `body_html` / `bodyHTML`, et écrire `.meloetta/attachments/` dans `src/adapters/github/attachments.rs` avec les plafonds 8, 5 Mio et 10 s.
- [X] T005 [US1] Appeler cette matérialisation depuis `src/adapters/github.rs` (REST) et `src/adapters/github/project.rs` (GraphQL) uniquement via `materialize_attachments`, pas depuis `issues_by_states` ni `refresh`.

## Phase 4: User Story 2 — Exposition aux agents (Priority: P1)

**Goal**: `issue.attachments` dans le Liquid et `localImage` Codex pour les raster du tour 1.

**Independent Test**: Rendu workflow et contrat Codex.

- [X] T006 [US2] Re-rendre le prompt après écriture dans `src/workflow.rs` et `src/orchestrator.rs`, et appliquer ce prompt dans `src/agent.rs` ainsi que `src/adapters/{codex,claude,grok,antigravity}.rs`.
- [X] T007 [US2] Injecter `localImage` pour PNG, JPEG et WebP disponibles du ticket au tour 1 dans `src/adapters/codex.rs`, en laissant les SVG en fichiers.
- [X] T008 [US2] Citer les images dans `WORKFLOW.md` lorsque `issue.attachments` n’est pas vide.

## Phase 5: User Story 4 — Sécurité et Git (Priority: P1)

**Goal**: Rejets sans fuite de jeton et dossier absent de `git status`.

**Independent Test**: Tests de politique d’URL, de format et d’exclude.

- [X] T009 [US4] Couvrir dans `src/adapters/github/attachments.rs` les hôtes, la redirection sans `Authorization`, les signatures et le SVG `<!DOCTYPE` / `<!ENTITY>`, ainsi que `git status` vide après écriture.

## Phase 6: User Story 3 — Images de revue (Priority: P2)

**Goal**: Chemins locaux dans `github_review_feedback`.

**Independent Test**: Enrichissement du JSON de revue sans réseau réel.

- [X] T010 [US3] Télécharger les images des revues, commentaires et fils dans `.meloetta/review-attachments/` et les ajouter au JSON dans `src/adapters/github/publish/review.rs` et `src/adapters/github/publish/session.rs`, sans renvoyer `bodyHTML`.

## Phase 7: Polish

- [X] T011 [P] Documenter le comportement dans `README.md`, `docs/github-adapter-profile.md` et `docs/github-project-adapter-profile.md`.
- [X] T012 Lancer la commande Cargo locale de `quickstart.md` et corriger les échecs.

## Dependencies

- T002 et T003 précèdent T004.
- T004 précède T005, T006, T009 et T010.
- T006 précède T007 et T008.
- T012 est le dernier.

## Parallel Example: US2 et documentation

T007 et T008 touchent des fichiers distincts après T006. T011 peut suivre T010.

## Implementation Strategy

Le socle et US1 livrent les fichiers. US2 et US4 rendent le comportement observable et sûr. US3 réutilise le même téléchargeur sur le retour de revue. MVP : T001 à T009.
