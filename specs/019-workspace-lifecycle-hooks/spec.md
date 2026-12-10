# Feature Specification: Exécuter les hooks du cycle de vie des workspaces

**Feature Branch**: `GH-6`

**Created**: 2026-12-10

**Status**: Draft

**Input**: Ticket GH-6 — Exécuter les hooks du cycle de vie des workspaces (`after_create`, `before_run`, `after_run`, `before_remove` et `hooks.timeout_ms`) conformément à [SPEC.md](../../SPEC.md) (§5.3.4, §6.2, §6.4, §9.2, §9.4, §15.3–15.4, §16.5, §17.2 et §18.1).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Configurer les hooks et le délai maximal dans le workflow (Priority: P1)

En tant qu’opérateur, je veux déclarer dans `WORKFLOW.md` les scripts optionnels `hooks.after_create`, `hooks.before_run`, `hooks.after_run`, `hooks.before_remove` ainsi que `hooks.timeout_ms`, avec validation stricte des valeurs invalides et prise en compte à chaud lors d’un rechargement valide.

**Why this priority**: Sans contrat de configuration validé, aucun hook ne peut être chargé, temporisé ni mis à jour à chaud.

**Independent Test**: Analyser des fichiers de workflow sans bloc `hooks`, avec un bloc `hooks` vide, avec des scripts multilignes, avec des valeurs valides et invalides de `hooks.timeout_ms`, et vérifier le rechargement à chaud.

**Acceptance Scenarios**:

1. **Given** un `WORKFLOW.md` sans bloc `hooks` ou avec `hooks: {}`, **When** la configuration est analysée, **Then** les quatre hooks valent « absent » et `hooks.timeout_ms` vaut `60000` (60 secondes).
2. **Given** un `WORKFLOW.md` définissant `hooks.timeout_ms` avec une valeur non positive (`0`, négative) ou non entière, ou un champ inconnu dans `hooks`, **When** la configuration est analysée, **Then** la validation échoue avec une erreur explicite.
3. **Given** un service actif dont le `WORKFLOW.md` est modifié avec de nouveaux scripts de hooks ou un nouveau `hooks.timeout_ms`, **When** le workflow est rechargé, **Then** les nouvelles valeurs s’appliquent aux prochaines exécutions de hooks sans redémarrage, et un rechargement invalide conserve la dernière configuration valide.

---

### User Story 2 - Exécuter `after_create` et `before_run` comme prérequis bloquants (Priority: P1)

En tant qu’opérateur, je veux que `after_create` s’exécute dans le workspace uniquement à sa création et que `before_run` s’exécute dans le workspace avant chaque tentative d’agent, afin d’initialiser ou synchroniser la copie et d’interrompre la préparation ou la tentative si l’un échoue ou dépasse le délai.

**Why this priority**: Les hooks bloquants protègent l’agent contre un workspace incomplet ou dans un état incohérent.

**Independent Test**: Lancer un ticket avec des scripts `after_create` et `before_run` dans un répertoire temporaire en vérifiant le répertoire courant, l’ordre d’exécution, la non-réexécution de `after_create` sur réutilisation, ainsi que les échecs et dépassements de délai.

**Acceptance Scenarios**:

1. **Given** un ticket sans copie existante et des hooks `after_create` et `before_run` valides, **When** la première tentative démarre, **Then** `after_create` s’exécute dans le répertoire du workspace nouvellement créé, suivi de `before_run` dans ce même répertoire, avant le lancement de l’agent.
2. **Given** une copie déjà existante appartenant au ticket, **When** une tentative suivante démarre, **Then** `after_create` n’est pas réexécuté, tandis que `before_run` s’exécute dans le workspace avant l’agent.
3. **Given** un hook `after_create` qui échoue (code de retour non nul) ou dépasse `hooks.timeout_ms`, **When** la préparation du workspace s’exécute, **Then** l’échec ou le délai dépassé est journalisé, la création du workspace est annulée sans laisser de copie prête, et ni `before_run`, ni l’agent, ni `after_run` ne sont exécutés.
4. **Given** un workspace préparé et un hook `before_run` qui échoue ou dépasse `hooks.timeout_ms`, **When** la tentative démarre, **Then** l’échec ou le délai dépassé est journalisé, la tentative est interrompue sans lancer l’agent ni `after_run`, la copie existante est conservée, et une relance est planifiée selon la politique de relance de l’orchestrateur.

---

### User Story 3 - Exécuter `after_run` et `before_remove` sans bloquer la suite du traitement (Priority: P1)

En tant qu’opérateur, je veux que `after_run` s’exécute dans le workspace après chaque tentative d’agent et que `before_remove` s’exécute dans le workspace avant sa suppression, tout en journalisant leurs échecs ou dépassements de délai sans empêcher la poursuite du cycle prévu.

**Why this priority**: Les hooks de fin de tentative et de pré-nettoyage servent à la collecte ou au ménage auxiliaire et ne doivent jamais bloquer le résultat d’une tentative ni la libération d’un workspace terminal.

**Independent Test**: Exécuter une tentative réussie, échouée et annulée avec un hook `after_run` en succès, en échec et en dépassement de délai, puis déclencher le nettoyage d’un workspace avec `before_remove` en succès, en échec et en dépassement de délai.

**Acceptance Scenarios**:

1. **Given** une tentative d’agent qui se termine (succès, échec, remise locale ou annulation), **When** la session de l’agent prend fin et que le workspace existe, **Then** `after_run` s’exécute dans le répertoire du workspace avant la finalisation de la tentative.
2. **Given** un hook `after_run` qui échoue ou dépasse `hooks.timeout_ms`, **When** la tentative d’agent s’est terminée, **Then** l’échec ou le délai dépassé est journalisé et ignoré, et l’issue initiale de la tentative (continuation, remise, relance ou nettoyage terminal) se poursuit normalement.
3. **Given** un ticket terminal disposant d’un workspace existant et appartenant au ticket, **When** le nettoyage s’exécute (au démarrage, à la réconciliation ou sur relance), **Then** `before_remove` s’exécute dans le répertoire du workspace avant sa suppression.
4. **Given** un hook `before_remove` qui échoue ou dépasse `hooks.timeout_ms`, **When** le nettoyage s’exécute, **Then** l’échec ou le délai dépassé est journalisé et ignoré, et la suppression du workspace se poursuit jusqu’à disparition du répertoire.

---

### Edge Cases

- Un ticket terminal sans workspace existant ne déclenche pas `before_remove` et le nettoyage réussit sans erreur.
- Un workspace dont le chemin comporte un lien symbolique ou dont la propriété ne correspond pas au ticket ne déclenche ni `after_create`, ni `before_run`, ni `after_run`, ni `before_remove`, et reste protégé.
- Un hook qui lance un sous-processus bloquant (par exemple une attente prolongée) est interrompu avec ses descendants lorsque `hooks.timeout_ms` expire, sans laisser de processus orphelin ni bloquer l’orchestrateur.
- Un hook produisant une sortie volumineuse ne bloque pas son exécution et sa sortie journalisée en cas d’échec ou de délai dépassé est tronquée.
- Lorsqu’une tentative active est annulée pour passage en état terminal, `after_run` s’exécute avant `before_remove` et avant la suppression du répertoire.
- Une annulation intervenant pendant `after_create` ou `before_run` arrête le hook en cours, supprime une copie en cours de création pour `after_create`, et n’exécute ni l’agent ni `after_run`.
- Les jetons d’authentification GitHub gérés par le service (lecture de tickets et publication) ne sont pas transmis à l’environnement des processus hooks.
- Une chaîne vide ou composée uniquement d’espaces dans un hook optionnel est traitée comme l’absence de script pour ce point du cycle de vie.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La configuration de workflow DOIT accepter une section optionnelle `hooks` contenant les champs optionnels `after_create`, `before_run`, `after_run`, `before_remove` (chaînes multilignes ou `null`) et `timeout_ms` (entier strictement positif).
- **FR-002**: Lorsque `hooks` ou `hooks.timeout_ms` est omis, `hooks.timeout_ms` DOIT prendre la valeur par défaut de `60000` ms (60 secondes). Toute valeur non entière ou inférieure ou égale à `0` pour `hooks.timeout_ms`, ainsi que toute clé inconnue sous `hooks`, DOIT faire échouer la validation de la configuration.
- **FR-003**: Chaque hook configuré et non vide DOIT être exécuté dans un shell local POSIX avec le répertoire absolu et validé du workspace comme répertoire courant (`cwd`), sans hériter des variables de jetons GitHub du service.
- **FR-004**: `hooks.after_create` DOIT s’exécuter uniquement lorsqu’un workspace vient d’être créé pour un ticket (`created_now = true`), et ne DOIT PAS s’exécuter lors de la réutilisation d’un workspace existant.
- **FR-005**: Un échec, un dépassement de délai ou une annulation de `hooks.after_create` DOIT faire échouer la création du workspace, supprimer le répertoire partiellement créé et empêcher l’exécution de `before_run`, de l’agent et de `after_run`.
- **FR-006**: `hooks.before_run` DOIT s’exécuter après la préparation réussie du workspace (création ou réutilisation) et avant le lancement de la session de l’agent pour chaque tentative.
- **FR-007**: Un échec ou un dépassement de délai de `hooks.before_run` DOIT interrompre la tentative courante sans lancer l’agent ni `after_run`, tout en conservant le workspace préparé et en laissant l’orchestrateur planifier la relance prévue.
- **FR-008**: `hooks.after_run` DOIT s’exécuter après la fin de chaque tentative d’agent ayant démarré (succès, échec, dépassement de délai ou annulation), tant que le répertoire du workspace existe et satisfait les invariants de sécurité.
- **FR-009**: Un échec ou un dépassement de délai de `hooks.after_run` DOIT être journalisé et ignoré afin que le traitement post-tentative conserve l’issue produite par l’agent.
- **FR-010**: `hooks.before_remove` DOIT s’exécuter avant la suppression d’un workspace existant dont le chemin et la propriété ont été vérifiés, lors du nettoyage initial, de la réconciliation terminale ou d’une relance observant un état terminal.
- **FR-011**: Un échec ou un dépassement de délai de `hooks.before_remove` DOIT être journalisé et ignoré afin que la suppression du workspace se poursuive jusqu’à son terme.
- **FR-012**: Chaque exécution de hook DOIT appliquer `hooks.timeout_ms` et terminer le groupe de processus du hook en cas de dépassement de délai.
- **FR-013**: Le service DOIT émettre des journaux structurés pour le démarrage, la réussite, l’échec et le dépassement de délai de chaque hook, incluant l’identifiant du ticket, le nom du hook et le chemin du workspace, avec une sortie tronquée en cas d’erreur ou de dépassement de délai.
- **FR-014**: Un rechargement à chaud valide de `WORKFLOW.md` DOIT réappliquer les scripts de hooks et `hooks.timeout_ms` aux exécutions de hooks ultérieures sans redémarrer le service.

### Key Entities

- **Configuration de hooks (`hooks`)**: Ensemble optionnel des quatre scripts de cycle de vie (`after_create`, `before_run`, `after_run`, `before_remove`) et du délai maximal partagé (`timeout_ms`, défaut `60000`).
- **Exécution de hook**: Lancement borné dans le temps d’un script de cycle de vie pour un ticket dans son répertoire de workspace, produisant un résultat structuré (succès, échec, délai dépassé ou annulation) et un extrait tronqué de sortie pour la journalisation.
- **Workspace**: Répertoire isolé et vérifié attribué à un ticket, créé puis réutilisé entre tentatives jusqu’au nettoyage terminal.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100 % des quatre hooks configurés (`after_create`, `before_run`, `after_run`, `before_remove`) s’exécutent dans le répertoire absolu du workspace exactement aux points de cycle de vie prescrits par Symphony §9.4, avec `after_create` exécuté une seule fois à la création.
- **SC-002**: `hooks.timeout_ms` vaut `60000` ms par défaut, rejette toute configuration invalide (`<= 0` ou non entière) avant démarrage ou rechargement, et interrompt tout hook dépassant le délai configuré (y compris ses processus enfants) dans un temps borné.
- **SC-003**: Les échecs et dépassements de délai de `after_create` et `before_run` bloquent 100 % du temps la préparation ou le démarrage de l’agent et sont journalisés, tandis que ceux de `after_run` et `before_remove` sont journalisés et laissent 100 % du temps la finalisation de la tentative ou la suppression du workspace aboutir.
- **SC-004**: Les journaux structurés contiennent les événements de démarrage, d’échec et de dépassement de délai des hooks avec troncature des sorties volumineuses et sans exposition des jetons GitHub du service.

## Assumptions

- Les scripts de hooks déclarés dans `WORKFLOW.md` sont considérés comme une configuration de confiance côté opérateur, conformément à Symphony §15.4.
- L’hôte POSIX dispose d’un shell `bash` accessible sur le `PATH` (fourni par l’empaquetage du projet et l’environnement de développement).
- Dans une tentative multi-tours, `before_run` s’exécute une fois avant le lancement de la session de l’agent et `after_run` une fois après sa terminaison, conformément à Symphony §16.5.
- En cas d’échec ou de dépassement de délai de `after_create` ou `before_run`, la tentative échoue de manière récupérable (relance avec backoff exponentiel de l’orchestrateur), permettant aussi la reprise après correction à chaud de `WORKFLOW.md`.
