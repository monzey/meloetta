# Feature Specification: Repli du relecteur automatique — GH-137

**Feature Branch**: `GH-137-automatic-review-fallback`

**Created**: 2026-12-24

**Status**: Draft

**Input**: User description: "Supporter un ordre de repli pour la revue automatique lorsque le relecteur principal est en quota"

Symphony [§8.4](../../SPEC.md#84-retry-and-backoff) traite un quota explicite comme une indisponibilité temporaire et choisit le prochain agent compatible. [§11.5](../../SPEC.md#115-tracker-writes-and-agent-tools-important-boundary) laisse la remise au workflow. La revue automatique avant cette remise est un choix d’implémentation déjà documenté : un seul relecteur, des instructions et une borne de tours. Ce ticket étend ce choix sans changer la remise humaine par défaut.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Déclarer un ordre de repli pour la revue (Priority: P1)

L’opérateur veut qu’un second agent déjà configuré puisse relire une pull request lorsque le relecteur principal n’a plus de quota. Il ajoute une liste ordonnée et facultative au réglage de revue automatique. Un workflow qui n’a pas cette liste conserve le relecteur unique actuel.

**Why this priority**: Sans déclaration valide, aucune bascule de revue n’est possible. L’absence du champ doit rester acceptée.

**Independent Test**: Charger un workflow avec la liste, un workflow sans la liste, puis les listes rejetées (agent inconnu, doublon, agent non configuré).

**Acceptance Scenarios**:

1. **Given** une revue automatique déjà valide, **When** la liste de repli est absente ou vide, **Then** le workflow est accepté et le seul relecteur reste l’agent déclaré.
2. **Given** des agents déjà listés comme agent principal ou agents de secours du workflow, **When** la revue automatique nomme l’un d’eux puis d’autres, distincts, dans l’ordre voulu, **Then** le workflow est accepté et l’ordre de préférence est cet agent puis la liste, dans l’ordre déclaré.
3. **Given** une liste qui contient un agent inconnu, un doublon de l’agent de revue ou d’un autre repli, ou un agent qui n’est ni l’agent principal ni un agent de secours du workflow, **When** le workflow est chargé, **Then** il est rejeté.

---

### User Story 2 - Relire tout de suite avec le repli disponible (Priority: P1)

Le relecteur principal atteint son quota pendant la revue automatique. Un agent de la liste de repli peut publier et n’est pas suspendu. La revue continue sur cet agent, dans la même copie, sans attendre le retour du principal et sans sauter la revue ni épuiser la borne de tours.

**Why this priority**: C’est le blocage observé. La revue reste suspendue jusqu’au reset alors qu’un repli configuré pourrait conclure.

**Independent Test**: Suspendre le relecteur principal, laisser le premier repli compatible libre, et vérifier qu’une session de revue démarre sur ce repli avant l’échéance du principal, avec la même trace de reprise qu’une bascule de quota, puis qu’un accord tient encore dans la borne configurée.

**Acceptance Scenarios**:

1. **Given** une revue en cours dont le premier agent de la préférence est suspendu pour quota et dont un agent suivant peut publier et n’est pas suspendu, **When** la revue doit démarrer ou reprendre, **Then** elle est lancée sur le premier agent suivant compatible, avant l’échéance du principal.
2. **Given** cette bascule, **When** l’opérateur consulte la tentative, **Then** elle indique la reprise depuis l’agent suspendu pour quota épuisé, comme une bascule de quota déjà connue.
3. **Given** une borne d’un seul tour et cette bascule de quota, **When** le repli rend un accord exploitable, **Then** la revue n’est ni contournée ni bloquée avant cet accord, et la remise suit le parcours déjà prévu.
4. **Given** un agent de repli qui ne peut pas publier, **When** le principal est suspendu, **Then** cet agent n’est pas choisi pour la revue.

---

### User Story 3 - Attendre la prochaine échéance de la politique (Priority: P1)

Tous les agents de la préférence de revue qui peuvent publier sont suspendus pour quota. La revue ne change pas d’agent hors de cette liste et n’est pas abandonnée. Elle attend l’échéance la plus proche parmi ces agents, puis reprend le même cycle.

**Why this priority**: Sans cette règle, la bascule pourrait attendre le mauvais agent ou bloquer la pull request alors qu’un reset plus tôt existe dans la liste.

**Independent Test**: Suspendre chaque agent de la préférence avec des échéances différentes et vérifier l’attente, l’agent associé à l’échéance la plus proche, puis la reprise de la même revue à cette échéance.

**Acceptance Scenarios**:

1. **Given** tous les agents de la préférence de revue compatibles avec la publication sont suspendus, **When** la revue doit reprendre, **Then** elle est mise en attente de quota jusqu’à l’échéance la plus proche de ces agents.
2. **Given** un agent configuré dans le workflow mais absent de la préférence de revue, et dont l’échéance est plus tôt, **When** les agents de la revue sont tous suspendus, **Then** l’attente suit les agents de la revue, pas cet agent extérieur.
3. **Given** cette attente, **When** l’échéance la plus proche est atteinte, **Then** la même revue reprend sur l’agent alors disponible, sans avoir compté l’attente comme un tour ni comme un blocage.

### Edge Cases

- Un workflow existant sans liste de repli de revue reste valide et ne change pas de relecteur.
- L’ordre déclaré dans la revue prime sur l’ordre des agents de secours du workflow.
- Le premier agent de la préférence qui peut publier et n’est pas suspendu reste choisi, y compris le principal lorsqu’il est libre.
- Un repli sans capacité de publication est ignoré pour la sélection et pour l’échéance d’attente.
- Une bascule ou une attente de quota ne consomme pas la borne de tours, ne remet pas la pull request sans verdict et ne la bloque pas comme un échec de revue.
- Si aucun agent de la préférence ne peut publier, le blocage d’agent de publication déjà existant s’applique.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La revue automatique accepte une liste de repli facultative. Absente ou vide, elle laisse le comportement actuel : un seul agent de revue.
- **FR-002**: La liste est rejetée si elle contient un agent inconnu, un doublon de l’agent de revue ou d’un autre élément de la liste, ou un agent qui ne figure pas parmi l’agent principal et les agents de secours du workflow.
- **FR-003**: L’ordre de préférence de la revue est l’agent déclaré, puis les agents de repli dans l’ordre écrit.
- **FR-004**: Pendant une revue automatique, le choix parcourt cette préférence. Il conserve l’exigence de capacité de publication et la suspension de quota déjà appliquées aux agents.
- **FR-005**: Si l’agent en tête est suspendu pour quota et qu’un agent suivant de la préférence peut publier et est libre, la revue démarre sur cet agent et enregistre la reprise de quota déjà utilisée lors d’une bascule.
- **FR-006**: Si tous les agents de la préférence retenus pour la publication sont suspendus, la revue attend le quota jusqu’à l’échéance la plus proche parmi eux.
- **FR-007**: Une bascule ou une attente due au quota ne consomme pas la borne de tours, ne saute pas la revue et ne bloque pas la pull request avant un verdict ou un échec de revue déjà défini.
- **FR-008**: Le guide de publication décrit la liste, son caractère facultatif, les agents admissibles, la bascule, l’attente de l’échéance la plus proche et le fait que le quota ne consomme pas la borne de tours.

### Key Entities

- **Politique de revue automatique**: agent de tête, liste ordonnée de repli, instructions et borne de tours. La préférence est la tête suivie de la liste.
- **Agents configurés**: l’agent principal du workflow et ses agents de secours. Tout relecteur doit en faire partie.
- **Suspension de quota**: un agent et l’échéance à laquelle il peut être repris. L’attente de revue retient la plus proche parmi les agents de la préférence concernés.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Tous les workflows de revue automatique déjà acceptés sans liste de repli le restent, et leur relecteur unique ne change pas.
- **SC-002**: Une liste valide est acceptée. Chaque liste inconnue, dupliquée ou hors des agents configurés est refusée au chargement.
- **SC-003**: Lorsque le relecteur de tête est suspendu et qu’un repli capable de publier est libre, la session de revue de ce repli est engagée avant l’échéance du relecteur de tête.
- **SC-004**: Lorsque tous les relecteurs compatibles de la politique sont suspendus, l’attente se termine à la plus proche de leurs échéances, et la même revue reprend alors.
- **SC-005**: Avec une borne d’un tour, une bascule de quota suivie d’un accord produit la remise prévue. Aucune remise n’a lieu avant le verdict, et la pull request n’est pas bloquée par cette bascule.

## Assumptions

- Les règles d’unicité et d’agent inconnu sont celles déjà appliquées à la liste de secours des agents du workflow. S’y ajoute l’appartenance aux agents configurés.
- La capacité de publication reste exigée pour lancer une revue ou pour participer à son échéance d’attente. Elle n’est pas une nouvelle condition de validation du fichier de workflow.
- La trace de reprise, le motif de quota épuisé et le motif d’attente de quota restent ceux déjà produits pour une bascule d’agent.
- La borne de tours continue de compter les tentatives de revue et les relances sur erreur transitoire. Un quota n’est ni l’une ni l’autre.
- Les agents configurés mais absents de la préférence de revue ne deviennent pas relecteurs automatiques.
- Le guide à mettre à jour est celui de la publication GitHub, section de la revue automatique avant la remise humaine. Le parcours sans revue automatique ne change pas.
