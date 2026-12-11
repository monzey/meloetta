# Spécification : Relance ciblée d’un ticket depuis le tableau de bord

**Feature Branch**: `GH-69-dashboard-ticket-retry`

**Created**: 2026-12-11

**Status**: Prête pour la planification

**Input**: Permettre de relancer un ticket bloqué depuis le tableau de bord sans redémarrer Meloetta (GH-69)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Relancer un ticket bloqué ou en attente via l’API locale (Priority: P1)

Un opérateur ayant corrigé la cause externe d’un échec définitif (par exemple une permission refusée ou un échec de préparation de copie), d’une remise locale ou d’une attente de relance planifiée demande la relance ciblée de ce ticket auprès du service local, sans redémarrer Meloetta ni interrompre les autres tickets en cours.

**Why this priority**: C’est le cœur fonctionnel du ticket : lever le blocage en mémoire (ou avancer l’échéance / réarmer une remise locale) de façon sûre, idempotente et sans perte des autres tentatives ni des métriques en mémoire.

**Independent Test**: Envoyer une demande locale de relance pour un ticket bloqué en échec définitif, un ticket en relance planifiée et un ticket en remise locale pendant qu’un autre ticket s’exécute ; vérifier la relance du ticket ciblé au prochain cycle, le journal structuré associé et l’absence d’interruption de l’autre tentative.

**Acceptance Scenarios**:

1. **Given** un ticket bloqué après un échec définitif pendant qu’un second ticket s’exécute, **When** l’opérateur demande la relance du ticket bloqué, **Then** le service accepte la demande, lève le blocage, journalise l’événement de relance opérateur, déclenche une vérification immédiate au cycle suivant et relance le ticket si un créneau est disponible, sans interrompre le second ticket ni effacer les métriques.
2. **Given** un ticket en attente d’une relance planifiée à une échéance future, **When** l’opérateur demande sa relance, **Then** l’échéance est ramenée à maintenant et la vérification/relance est déclenchée au cycle suivant.
3. **Given** un ticket en remise locale dont la copie porte le marqueur de remise locale, **When** l’opérateur demande sa relance, **Then** le marqueur de remise locale est retiré de façon sûre (après vérification d’appartenance et d’absence de lien symbolique) et le ticket redevient planifié pour vérification immédiate.
4. **Given** un ticket déjà en cours d’exécution, **When** une demande de relance est reçue pour ce ticket, **Then** le service répond par un conflit explicite et n’interrompt pas la tentative active.
5. **Given** un identifiant inconnu de l’état en mémoire, **When** une demande de relance est reçue, **Then** le service répond par une erreur « introuvable ».

---

### User Story 2 - Respecter l’éligibilité, les dépendances, les quotas, la concurrence et l’isolation locale (Priority: P1)

Lorsqu’une relance opérateur est acceptée, le service applique strictement les règles habituelles de routage, de dépendances bloquantes, de quotas d’agents et de concurrence, et refuse toute requête provenant d’une origine croisée non autorisée.

**Why this priority**: Une relance manuelle ne doit jamais contourner l’isolation du serveur local ni lancer un ticket fermé, non labellisé, bloqué par une dépendance, au-delà du plafond de concurrence ou sur un agent suspendu pour quota.

**Independent Test**: Déclencher une relance opérateur dans chaque cas restrictif (ticket devenu inéligible ou fermé, ticket avec bloqueur actif, plafond de concurrence saturé, agent en suspension de quota, requête cross-origin) et vérifier le comportement attendu dans chaque cas.

**Acceptance Scenarios**:

1. **Given** un ticket bloqué dont le label requis a été retiré, qui est fermé ou qui possède une dépendance bloquante active dans le tracker, **When** l’opérateur demande sa relance, **Then** le cycle de vérification relit le tracker, refuse le lancement, retire la relance (et nettoie la copie si le ticket est terminal).
2. **Given** tous les créneaux de concurrence (global ou par état) occupés par d’autres tentatives actives, **When** l’opérateur demande la relance d’un ticket bloqué, **Then** les tentatives actives continuent normalement et le ticket relancé attend un créneau disponible dans la file de relance.
3. **Given** tous les agents compatibles en suspension de quota, **When** l’opérateur demande la relance d’un ticket bloqué ou en attente de quota, **Then** la suspension de quota reste respectée et le ticket reste en attente jusqu’à l’échéance du quota.
4. **Given** une requête de relance portant une origine ou des métadonnées de requête cross-site (ou un en-tête `Host` non local), **When** elle atteint le serveur local, **Then** la requête est refusée avant toute mutation de l’état de l’orchestrateur.

---

### User Story 3 - Déclencher la relance depuis le panneau Détails du tableau de bord (Priority: P2)

Depuis la vue Détails d’un ticket dans le tableau de bord local, l’opérateur voit un bouton **Relancer** uniquement lorsque le ticket est dans un état relançable, obtient un retour immédiat pendant et après l’envoi, et conserve un flux temps réel fluide.

**Why this priority**: Permet à l’opérateur d’intervenir directement dans l’interface web locale sans outil externe ni commande manuelle.

**Independent Test**: Afficher le panneau Détails pour différents états (échec définitif, relance planifiée, remise locale, tentative active, PR prête pour revue), vérifier la présence ou l’absence du bouton **Relancer**, puis simuler une interaction (en cours, succès, erreur API) en vérifiant le retour visuel et la continuité du flux temps réel.

**Acceptance Scenarios**:

1. **Given** un ticket en échec définitif, en relance planifiée ou en remise locale, **When** l’opérateur ouvre le panneau Détails, **Then** le bouton **Relancer** est visible et activable.
2. **Given** un ticket en cours d’exécution, en PR prête pour revue, publié ou retiré, **When** l’opérateur ouvre le panneau Détails, **Then** le bouton **Relancer** n’est pas affiché.
3. **Given** l’opérateur clique sur **Relancer**, **When** la requête est en cours puis aboutit (ou échoue), **Then** le bouton indique l’envoi en cours sans double soumission, affiche ensuite un message clair de succès ou l’erreur renvoyée par le service, et le flux temps réel du tableau de bord reste actif et non bloqué.

---

### Edge Cases

- Que se passe-t-il si l’opérateur clique sur **Relancer** alors qu’une modification de `WORKFLOW.md` vient de corriger une erreur de configuration ou de prompt ? Le rechargement du workflow s’applique avant la vérification et la relance, sans redémarrer Meloetta.
- Que se passe-t-il si le ticket est connu en mémoire mais n’est dans aucun état relançable (par exemple déjà prêt pour revue ou publié sans échec) ? La demande est refusée par un conflit explicite sans modifier son état.
- Que se passe-t-il si le retrait du marqueur de remise locale échoue (droits insuffisants, marqueur invalide ou lien symbolique) ? Le marqueur invalide n’est pas suivi ni supprimé de façon dangereuse, l’erreur est remontée à l’opérateur et le ticket n’est pas relancé tant que la cause persiste.
- Que se passe-t-il si deux demandes de relance arrivent quasi simultanément ou si le ticket démarre juste avant la réception de la seconde demande ? La première met en file/relance et la seconde voit soit la file déjà avancée soit un conflit si l’exécution a commencé, sans jamais lancer deux tentatives simultanées pour le même ticket.
- Que se passe-t-il si l’opérateur change de ticket ou ferme le panneau Détails pendant qu’une requête de relance est en cours ? Le retour de la requête terminée ne pollue pas l’état visuel d’un autre ticket sélectionné.
- Que se passe-t-il si le client appelle la route de relance avec une méthode non prise en charge (par exemple `GET`) ? Le serveur renvoie une erreur de méthode non autorisée (`405`).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le service DOIT exposer une action locale `POST /api/v1/{issue_identifier}/retry` uniquement sur le serveur local lié à `127.0.0.1` et refuser les méthodes non autorisées.
- **FR-002**: Le serveur local DOIT rejeter avec une erreur d’accès interdit toute demande de relance présentant une origine, une métadonnée de requête ou un hôte non same-origin / non local, sans modifier l’état de l’orchestrateur.
- **FR-003**: Pour un ticket en échec définitif (bloqué), en relance planifiée ou en remise locale, la demande de relance DOIT lever l’état bloqué (ou avancer l’échéance de la relance planifiée à maintenant), retirer de façon sûre le marqueur `.git/meloetta-local-handoff` s’il est applicable/demandé, enregistrer un événement structuré `event = "operator_retry_requested"`, mettre à jour la projection du tableau de bord et déclencher une vérification/relance immédiate au prochain cycle.
- **FR-004**: Pour un ticket déjà en cours d’exécution, la demande de relance DOIT renvoyer un conflit explicite (`409 Conflict`) sans interrompre ni altérer la tentative active.
- **FR-005**: Pour un identifiant inconnu de l’état courant en mémoire, la demande de relance DOIT renvoyer `404 Not Found` avec une enveloppe JSON d’erreur cohérente.
- **FR-006**: Pour un ticket connu qui n’est ni actif ni dans un état relançable (par exemple prêt pour revue, publié ou retiré), la demande de relance DOIT renvoyer `409 Conflict` avec un code d’erreur explicite sans modifier son état.
- **FR-007**: Toute relance déclenchée par l’opérateur DOIT passer par la réconciliation et la file d’ordonnancement normales de l’orchestrateur afin de respecter intégralement les labels requis, l’état actif/terminal dans le tracker, les dépendances `blocked_by`, les quotas d’agents et les plafonds de concurrence (`max_concurrent_agents` et `max_concurrent_agents_by_state`), ainsi que le rechargement à chaud de `WORKFLOW.md`.
- **FR-008**: La relance d’un ticket ciblé ne DOIT jamais interrompre les autres tentatives en cours ni effacer l’état, les métriques ou l’historique récent en mémoire.
- **FR-009**: Le détail d’un ticket exposé au tableau de bord DOIT refléter avec exactitude si le ticket est actuellement relançable, afin que l’interface ne duplique pas la logique interne de l’orchestrateur.
- **FR-010**: Le panneau Détails du tableau de bord DOIT afficher le bouton **Relancer** uniquement lorsque le ticket est dans un état relançable (échec définitif, relance planifiée ou remise locale).
- **FR-011**: Lors d’un clic sur **Relancer**, l’interface DOIT empêcher les envois redondants pendant l’appel, afficher un retour clair (en cours, succès ou message d’erreur issu de la réponse du serveur) et préserver le fonctionnement continu du flux temps réel SSE.
- **FR-012**: La documentation `README.md` DOIT expliquer comment relancer un ticket bloqué, en relance planifiée ou en remise locale depuis le tableau de bord local (et via l’endpoint local) sans redémarrer Meloetta.

### Key Entities *(include if feature involves data)*

- **Commande de relance opérateur**: Requête transmise de l’interface HTTP locale vers la boucle unique d’orchestration pour un `issue_identifier`, avec option de retrait du marqueur de remise locale et réponse synchrone sur l’issue de l’acceptation.
- **État relançable du ticket**: Statut dérivé de l’état autoritatif de l’orchestrateur (absent de `running` et présent dans les échecs définitifs bloqués, les relances planifiées, les remises locales ou le nettoyage en attente).
- **Marqueur de remise locale**: Fichier régulier `.git/meloetta-local-handoff` dans une copie vérifiée comme appartenant au ticket courant, empêchant une relance automatique tant qu’il est présent.

### Exigences Symphony couvertes

- **SPEC §7.1, §7.3, §7.4** — Machine à états d’orchestration, autorité unique de mutation et garantie d’idempotence sans double lancement.
- **SPEC §8.2, §8.3, §8.4** — Règles d’éligibilité, contrôle de concurrence global et par état, et gestion des relances.
- **SPEC §13.7** — Extension HTTP locale d’observabilité et déclencheur opérationnel (`POST`), codes d’erreur JSON cohérents et `405 Method Not Allowed`.
- **SPEC §14.4** — Point d’intervention opérateur sans redémarrage complet du service.
- **SPEC §15.1, §15.2** — Frontière de confiance locale (`127.0.0.1`, protection same-origin) et sûreté du système de fichiers pour la manipulation du marqueur de remise locale.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un opérateur peut réarmer et relancer un ticket en échec définitif, en relance planifiée ou en remise locale en un clic depuis le panneau Détails (ou une requête HTTP locale) sans redémarrer le service ni interrompre aucune autre tentative active.
- **SC-002**: 100 % des scénarios de garde-fou (ticket actif `409`, ticket inconnu `404`, ticket non relançable `409`, origine croisée `403`, méthode invalide `405`, inéligibilité tracker / `blocked_by`, quotas actifs, concurrence saturée) sont couverts par des tests automatisés déterministes.
- **SC-003**: Le panneau Détails affiche le bouton **Relancer** exactement pour les trois états relançables et présente un retour explicite (en cours, succès, erreur) sans interrompre la réception des mises à jour temps réel.
- **SC-004**: `README.md` décrit clairement la procédure de relance depuis le tableau de bord et l’endpoint local.

## Assumptions

- Le serveur du tableau de bord reste strictement lié à `127.0.0.1` et ne fournit pas d’authentification distante ; la sécurité repose sur la frontière de confiance locale et la vérification same-origin sur les requêtes mutantes.
- Par défaut, une relance opérateur sur un ticket en remise locale (ou possédant un marqueur `.git/meloetta-local-handoff`) retire automatiquement ce marqueur, sauf si l’appelant demande explicitement `{"clear_local_handoff": false}`.
- Un ticket publié avec succès (`published` / `review_ready`) n’est pas considéré comme un ticket bloqué en échec définitif : le bouton **Relancer** ne s’y affiche pas et l’API renvoie `409 Conflict`.
- Les tests d’intégration locaux Cargo utilisent la sélection de cibles sans socket local indiquée par le workflow du dépôt ; la suite complète s’exécute en CI (`nix.yml`).
