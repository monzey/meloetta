# Tasks: Pièces jointes GitHub étendues

**Input**: Design documents from `/specs/GH-132-github-file-attachments/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/attachments.md, quickstart.md

**Tests**: Demandés par le ticket. Les tests du module `attachments` et les contrats sans socket couvrent les schémas d’URL, les redirections privées, les commentaires et les formats.

**Organization**: Une phase par user story, après le socle de classification partagé.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Fichiers distincts, sans dépendance sur une tâche inachevée
- **[Story]**: US1 à US5

## Phase 1: Setup

**Purpose**: Confirmer le point d’extension, sans nouvelle dépendance

- [x] T001 Vérifier que `Cargo.toml` ne gagne aucune crate et que le point d’extension reste `src/adapters/github/attachments.rs`

---

## Phase 2: Foundational

**Purpose**: Politique d’URL, de jeton et de transport commune à toutes les stories

**⚠️ CRITICAL**: Aucune story ne se termine avant cette phase

- [x] T002 Étendre `Transport::hop` dans `src/adapters/github/attachments.rs` avec un `Accept` facultatif, transmis par `AssetClient` seulement pour un asset d’API
- [x] T003 Classer dans `src/adapters/github/attachments.rs` les releases du même dépôt, les assets `api.github.com`, les fichiers `user-attachments/files`, les liens `blob?raw=true` et `/raw/` réécrits vers `raw.githubusercontent.com`, et n’autoriser `objects.githubusercontent.com` ainsi que `release-assets.githubusercontent.com` qu’après redirection, sans jeton

**Checkpoint**: Une URL hors liste ne part pas sur le réseau. Le jeton ne suit pas une redirection.

---

## Phase 3: User Story 1 — Fichier sans commit binaire (Priority: P1)

**Goal**: Assets de release, liens bruts du dépôt et fichiers GitHub deviennent des fichiers locaux

**Independent Test**: Redirection signée sans jeton, réécriture `raw`, lien `user-attachments/files`, lien externe ignoré

- [x] T004 [US1] Couvrir dans `src/adapters/github/attachments.rs` la redirection release et asset d’API sans jeton au second saut, l’en-tête `application/octet-stream` réservé à l’API, la réécriture `blob?raw=true` et `/raw/`, le lien `user-attachments/files`, et l’absence d’entrée pour un lien Markdown externe
- [x] T005 [US1] Extraire les liens Markdown autorisés dans `src/adapters/github/attachments.rs` et télécharger la cible canonique avec la politique de jeton de T003

**Checkpoint**: US1 démontrable sans les nouveaux formats ni les commentaires

---

## Phase 4: User Story 2 — PDF, texte et rejets (Priority: P1)

**Goal**: PDF par signature, textes UTF-8 bornés, binaires refusés

**Independent Test**: `%PDF-`, extensions texte, octet nul, ELF et ZIP

- [x] T006 [US2] Tester dans `src/adapters/github/attachments.rs` la signature `%PDF-`, les extensions `.txt`, `.log`, `.md`, `.json`, `.yaml`, `.yml`, `.toml`, `.csv`, `.diff`, `.patch` en UTF-8 sans octet nul, et le rejet `invalid_format` d’un ELF, d’un ZIP et d’un texte à octet nul
- [x] T007 [US2] Reconnaître ces contenus dans `media_of` de `src/adapters/github/attachments.rs` et nommer le fichier avec l’extension du data-model (`pdf`, extension texte, `jpg` pour JPEG). Contrainte : 5 Mio, signatures d’image et PDF prioritaires sur l’extension, extension lue sur le nom d’URL puis sur le libellé

**Checkpoint**: Une pièce acceptée a `status=available` et un `media` du data-model

---

## Phase 5: User Story 3 — Commentaires d’issue (Priority: P1)

**Goal**: Corps et commentaires partagent 8 téléchargements et 16 entrées

**Independent Test**: Deux textes, un seul budget. Échec de lecture non bloquant. Trois pages maximum.

- [x] T008 [US3] Tester dans `src/adapters/github/attachments.rs` le budget partagé de 8 téléchargements et 16 entrées entre corps et commentaires, l’ordre des index, et l’analyse d’une page JSON `body` / `body_html` qui ignore un commentaire vide
- [x] T009 [US3] Lire au plus trois pages `GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100` avec `Accept: application/vnd.github.html+json` depuis `src/adapters/github.rs`, les passer à la matérialisation, et appeler le même chemin depuis `src/adapters/github/project.rs`. Un échec ou une annulation ne retire pas les pièces du corps. Ne pas appeler cette lecture depuis `issues_by_states` ni `refresh`. Si le corps a déjà 16 références, ne pas interroger les commentaires

**Checkpoint**: US3 indépendant des libellés de prompt

---

## Phase 6: User Story 4 — Prompt et Codex (Priority: P1)

**Goal**: Tous les agents voient les pièces. Codex n’injecte que les raster

**Independent Test**: Le prompt cite un PDF. Le premier tour Codex n’a pas de `localImage` pour le PDF ni le texte.

- [x] T010 [P] [US4] Étendre `tests/codex_contract.rs` pour qu’un PDF et un `.txt` disponibles ne deviennent pas `localImage`, tout en conservant le PNG du premier tour
- [x] T011 [US4] Présenter les pièces dans `WORKFLOW.md` et le repli de `src/orchestrator.rs` comme des pièces jointes, et ajuster `tests/workflow.rs` pour le titre affiché seulement lorsqu’une pièce existe

**Checkpoint**: `media` hors `png|jpeg|webp` reste un fichier local

---

## Phase 7: User Story 5 — Revues (Priority: P2)

**Goal**: Les mêmes hôtes et formats s’appliquent au retour de revue

**Independent Test**: Un commentaire de revue qui cite un PDF de release du dépôt écrit un fichier sous `.meloetta/review-attachments/` sans jeton après redirection

- [x] T012 [US5] Couvrir ce cas dans `src/adapters/github/attachments.rs` via `enrich_with`, sans renvoyer `bodyHTML`

**Checkpoint**: Le plafond de revue reste distinct de celui du ticket

---

## Phase 8: Polish

**Purpose**: Documentation opérateur et vérification locale

- [x] T013 [P] Décrire les nouvelles sources, les commentaires, les formats et l’absence de jeton après redirection dans `docs/github-adapter-profile.md`, `docs/github-project-adapter-profile.md` et `docs/security.md`
- [x] T014 [P] Ajuster la puce « En bref » de `README.md` et la mention de `docs/security.md` dans `AGENTS.md` pour parler de pièces jointes, sans ajouter de guide
- [x] T015 Exécuter la commande Cargo autorisée par le workflow, dans devenv si disponible, et corriger les échecs de ces cibles

---

## Dependencies & Execution Order

### Phase Dependencies

- Setup (Phase 1) → Foundational (Phase 2) → US1 à US5 → Polish
- US1 dépend de la classification (T003)
- US2 dépend de l’extraction (T005) pour les tests de bout en bout, et de `media_of` pour le contenu
- US3 dépend du budget partagé et de T005
- US4 dépend des valeurs `media` de T007
- US5 dépend de T003 et T007

### User Story Dependencies

- **US1**: après T003
- **US2**: après T005 pour un téléchargement complet, tests de `media_of` parallélisables avec US1
- **US3**: après T005
- **US4**: après T007
- **US5**: après T007

### Parallel Opportunities

- T010 peut avancer dès que les valeurs `media` sont figées, en parallèle de T011
- T013 et T014 touchent des fichiers distincts
- T004 et T006 touchent le même fichier de tests : les enchaîner

### Parallel Example: User Story 4

```text
T010 tests/codex_contract.rs
T011 WORKFLOW.md, src/orchestrator.rs, tests/workflow.rs
```

### Implementation Strategy

MVP = Phase 2 + US1 (fichiers de release et liens bruts, jeton maîtrisé).
Puis US2 (formats), US3 (commentaires), US4 (prompt et Codex), US5 (revues), docs et tests.

## Notes

- Les tests `TcpListener` restent dans `github_contract` et ne sont pas lancés ici.
- Le filtre Codex existant `png|jpeg|webp` dans `src/adapters/codex.rs` reste la règle. T010 le verrouille pour PDF et texte.
