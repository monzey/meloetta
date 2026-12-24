# Feature Specification: Activer la boucle de revue automatique — GH-135

**Feature Branch**: `GH-135-activer-revue-auto`

**Created**: 2026-12-24

**Status**: Draft

**Input**: User description: "Activer la boucle de revue automatique dans WORKFLOW.md avant la remise humaine en In Review, selon github_publish.review.automatic documenté dans docs/github-publish.md."

Symphony §§5.2, 5.4, 11.5 et 12. La politique de workflow et le prompt restent dans `WORKFLOW.md` (§5.2, §5.4, §12). Les écritures de suivi passent par les outils de l’agent (§11.5). Le moteur de revue automatique est déjà livré (GH-114) ; ce ticket l’active pour le dépôt Meloetta et aligne le prompt du développeur. Aucun secret ne doit apparaître dans les observations (§15.3, §15.5).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Revue automatique avant la colonne humaine (Priority: P1)

L’opérateur veut qu’un relecteur automatique examine chaque changement publié avant que la carte passe en revue humaine. Le workflow du dépôt conserve la destination `In Review` et le fichier de CI `nix.yml`, et ajoute une politique automatique : l’agent `codex` déjà configuré, trois tours au plus, et des consignes adaptées à Meloetta.

**Why this priority**: Sans cette politique, la remise humaine reste immédiate après la CI. C’est le changement demandé par le ticket.

**Independent Test**: Charger le `WORKFLOW.md` du dépôt. La revue conserve `In Review` et `nix.yml`. Le bloc automatique nomme `codex`, fixe la borne à 3 et contient les consignes de contrôle listées ci-dessous. Un agent absent de la préférence configurée, une consigne vide ou une borne nulle restent refusés par la validation existante.

**Acceptance Scenarios**:

1. **Given** le workflow du dépôt, **When** il est chargé, **Then** `github_publish.review` conserve `status: In Review` et `workflow: nix.yml`, et `automatic` indique `agent: codex` et `max_rounds: 3`.
2. **Given** les consignes du relecteur, **When** on les lit, **Then** elles demandent de comparer le diff aux critères du ticket et aux artefacts Spec Kit `spec.md`, `plan.md` et `tasks.md`, de vérifier la conformité à `AGENTS.md`, `SPEC.md` et à la constitution, l’absence de fuite de secrets, la couverture de tests et la mise à jour de la documentation dans `docs/` plutôt que dans `README.md`.
3. **Given** une correction demandée par ce relecteur, **When** il la formule, **Then** chaque correction indique le fichier, le risque et un exemple concret.
4. **Given** un workflow sans bloc `automatic`, **When** il est chargé, **Then** la remise humaine documentée reste inchangée. Ce dépôt, lui, active le bloc.

---

### User Story 2 - Le développeur s’arrête quand la revue automatique est en attente (Priority: P1)

Après publication, le développeur appelle la remise. Si la réponse signale que la revue automatique est en attente, il termine sa tentative. Meloetta lance ensuite le relecteur. Le développeur ne marque pas lui-même la carte `In Review`.

**Why this priority**: Sans cette consigne, l’agent développeur pourrait traiter l’attente comme un échec et republier ou forcer la remise humaine.

**Independent Test**: Rendre le prompt du dépôt pour un ticket avec description. La section « Passage en revue » indique qu’après `github_publish`, une réponse `automatic_review_pending` de `github_handoff` termine la tentative afin que Meloetta lance la revue automatique.

**Acceptance Scenarios**:

1. **Given** une publication réussie et la revue automatique activée, **When** `github_handoff` renvoie `automatic_review_pending`, **Then** le prompt demande à l’agent développeur de terminer la tentative.
2. **Given** cette fin de tentative, **When** le développeur s’arrête, **Then** Meloetta peut vérifier la CI `nix.yml` puis lancer la revue automatique. Après accord, la carte peut passer en `In Review`.
3. **Given** un workflow de publication sans revue, **When** le prompt est rendu, **Then** les consignes de remise en revue restent absentes.

---

### User Story 3 - Reprendre après une demande de corrections (Priority: P1)

Quand le relecteur automatique demande des corrections, la tentative suivante du développeur en tient compte, dans le périmètre du ticket, puis publie un nouveau commit sur la même pull request.

**Why this priority**: Une revue qui demande des corrections n’a de valeur que si la reprise les traite.

**Independent Test**: Le prompt rendu contient, dans « Retours de revue », la prise en compte des observations d’une revue automatique ayant demandé des corrections.

**Acceptance Scenarios**:

1. **Given** une revue automatique qui a demandé des corrections, **When** le développeur reprend la copie, **Then** le prompt demande de traiter ces observations encore applicables, avec le fichier, le risque et l’exemple fournis.
2. **Given** ces corrections appliquées, **When** le développeur republie, **Then** il le fait par un nouveau commit sur la même pull request, pour une nouvelle revue.
3. **Given** une pull request fermée, fusionnée ou hors périmètre, **When** l’outil de retours le signale, **Then** la tentative s’arrête avant toute publication, comme aujourd’hui.

---

### Edge Cases

- Une réponse `automatic_review_pending` arrive avant que la CI soit verte : le développeur termine quand même la tentative. Le suivi de CI reste du ressort de Meloetta.
- Une observation déjà couverte par la copie, ou hors périmètre du ticket, n’est pas réappliquée.
- Les observations ne recopient pas de secret. Le relecteur signale une fuite sans en reproduire la valeur.
- Une borne nulle, une consigne vide ou un agent hors de `agent.kind` / `agent.fallback` n’est pas une politique valide.
- Le prompt n’introduit aucune variable de gabarit inconnue : le rendu strict échouerait.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le workflow du dépôt DOIT activer `github_publish.review.automatic` tout en conservant `status: In Review` et `workflow: nix.yml`.
- **FR-002**: L’agent de revue DOIT être `codex`, déjà présent dans la préférence d’agents du workflow et disposant des outils de publication.
- **FR-003**: La borne DOIT être l’entier positif 3.
- **FR-004**: Les consignes DOIVENT être concises et couvrir le diff, les artefacts Spec Kit (`spec.md`, `plan.md`, `tasks.md`), `AGENTS.md`, `SPEC.md`, la constitution, l’absence de fuite de secrets, la couverture de tests et la documentation dans `docs/` plutôt que dans `README.md`.
- **FR-005**: Les consignes DOIVENT demander, pour chaque correction, le fichier, le risque et un exemple concret.
- **FR-006**: La section « Passage en revue » DOIT indiquer qu’après `github_publish`, si `github_handoff` renvoie `automatic_review_pending`, l’agent développeur termine sa tentative afin que Meloetta lance la revue automatique.
- **FR-007**: La section « Retours de revue » DOIT demander de prendre en compte, à la reprise, les observations d’une revue automatique qui a demandé des corrections.
- **FR-008**: Le workflow DOIT rester chargeable et rendable par le parseur existant, sans variable de gabarit inconnue.
- **FR-009**: `README.md` NE DOIT PAS recevoir de nouvelle section de référence. La documentation de l’option reste celle de `docs/github-publish.md`.

### Key Entities

- **Politique de revue automatique**: agent, consignes non vides et nombre maximal de tours, rattachée à la revue déjà configurée.
- **Tentative développeur**: publication, appel de remise, arrêt sur attente de revue automatique, reprise sur observations.
- **Observation de revue**: texte de correction associé à une pull request et à un commit, exploitable à la reprise sans secret.

### Assumptions

- Le comportement moteur (attente, session de relecteur, transmission des observations, borne) est celui déjà livré et décrit dans `docs/github-publish.md`. Ce ticket ne le réimplémente pas.
- `codex` est l’agent principal (`agent.kind`) et `grok` reste le repli. Le relecteur est `codex`, comme demandé.
- Les contrôles locaux restent la commande Cargo sans socket du workflow. La suite complète, y compris les cibles qui ouvrent un socket, reste dans le job `test` de `nix.yml`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Le workflow du dépôt se charge sans erreur et expose une revue automatique à 3 tours avec l’agent `codex`, tout en conservant la destination humaine `In Review` et le workflow `nix.yml`.
- **SC-002**: Le prompt rendu d’un ticket décrit contient la consigne d’arrêt lorsque `github_handoff` renvoie `automatic_review_pending`, et la consigne de reprise après une demande de corrections automatique.
- **SC-003**: Les consignes du relecteur citent les cinq contrôles du ticket (critères et artefacts, conformité, secrets, tests, documentation) et le triplet fichier / risque / exemple.
- **SC-004**: Aucune section de référence n’est ajoutée à `README.md`.
