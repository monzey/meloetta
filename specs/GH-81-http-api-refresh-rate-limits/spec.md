# Spécification : Conformité de l’API HTTP locale avec Symphony §13.7.2 (`POST /api/v1/refresh` et `rate_limits`)

**Feature Branch**: `GH-81-http-api-refresh-rate-limits`

**Created**: 2026-12-11

**Status**: Prête pour la planification

**Input**: Compléter la conformité de l’API HTTP avec Symphony §13.7.2 (`POST /api/v1/refresh`, `rate_limits`, `session_id` et `state`) (GH-81)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Déclencher immédiatement un cycle de réconciliation et de sondage via `POST /api/v1/refresh` (Priority: P1)

Un opérateur ou un outil local souhaite forcer immédiatement la réconciliation des tentatives actives et le sondage du tracker sans attendre la fin du `poll_interval`, en envoyant une requête locale `POST /api/v1/refresh` qui renvoie une acceptation asynchrone et coalesce les demandes rapprochées.

**Why this priority**: `POST /api/v1/refresh` fait partie des endpoints minimums requis par `SPEC.md` §13.7.2 lorsqu’une implémentation embarque l’extension HTTP optionnelle (§18.2). Il permet de réagir sans délai à une modification de tickets ou de workflow.

**Independent Test**: Envoyer `POST /api/v1/refresh` (corps vide et `{}`) sur une instance configurée avec un `poll_interval` long, vérifier le réveil immédiat de la réconciliation et du sondage (détection et lancement d’un nouveau ticket éligible ou arrêt d’un ticket devenu inéligible), la réponse `202 Accepted` conforme au schéma §13.7.2, le coalescing des requêtes concurrentes ou rapprochées, et tous les garde-fous d’erreur (`403`, `405`, `400`, `503`).

**Acceptance Scenarios**:

1. **Given** l’orchestrateur en attente de son prochain sondage périodique et un nouveau ticket éligible apparu dans le tracker (ou un ticket actif devenu inéligible), **When** l’opérateur envoie une requête locale same-origin `POST /api/v1/refresh` avec un corps vide ou `{}`, **Then** le service répond immédiatement `202 Accepted` avec `{"queued": true, "coalesced": false, "requested_at": "<RFC3339>", "operations": ["poll", "reconcile"]}` et l’orchestrateur exécute aussitôt le rechargement du workflow, la réconciliation des tentatives actives et le sondage du tracker.
2. **Given** une demande de rafraîchissement déjà en file ou en cours d’exécution, **When** une ou plusieurs requêtes `POST /api/v1/refresh` supplémentaires arrivent avant la fin de ce cycle, **Then** les demandes suivantes répondent `202 Accepted` avec `"coalesced": true` sans empiler de cycles redondants, puis une nouvelle demande reçue une fois le cycle terminé repart avec `"coalesced": false`.
3. **Given** une requête `POST /api/v1/refresh` provenant d’une origine croisée (`Origin` non locale ou port différent, `Origin: null`, `Sec-Fetch-Site: cross-site`, `Referer` externe ou `Host` non local), **When** elle atteint le serveur local, **Then** le serveur renvoie `403 Forbidden` dans l’enveloppe JSON d’erreur et ne déclenche aucun cycle de rafraîchissement.
4. **Given** une requête sur `/api/v1/refresh` avec une méthode HTTP non prise en charge (par exemple `GET /api/v1/refresh`), **When** elle atteint le serveur local, **Then** le serveur renvoie `405 Method Not Allowed` (et ne traite pas `"refresh"` comme un identifiant de ticket).
5. **Given** une requête `POST /api/v1/refresh` avec un corps JSON malformé, contenant des champs inconnus ou dépassant la taille maximale autorisée, **When** elle atteint le serveur local, **Then** le serveur renvoie `400 Bad Request` dans l’enveloppe JSON `{"error":{"code":...,"message":...}}` sans déclencher de rafraîchissement.
6. **Given** un serveur HTTP dont le canal vers l’orchestrateur est indisponible ou fermé, **When** une requête valide `POST /api/v1/refresh` arrive, **Then** le serveur renvoie `503 Service Unavailable` dans l’enveloppe JSON d’erreur.

---

### User Story 2 - Exposer `rate_limits` assaini dans `GET /api/v1/state` et dans le flux SSE (Priority: P1)

Un opérateur ou un outil de supervision interrogeant `GET /api/v1/state` (ou abonné à `GET /api/v1/events`) consulte le dernier instantané de limites de débit observé par l’orchestrateur, sans jamais recevoir de jeton, d’en-tête HTTP sensible ou de donnée secrète d’intégration.

**Why this priority**: `rate_limits` est un champ de référence de `SPEC.md` §13.3 et §13.7.2, déjà suivi en interne pour les journaux `session_metrics`, mais absent de l’API HTTP. Son exposition doit respecter strictement `SPEC.md` §15.3.

**Independent Test**: Interroger `GET /api/v1/state` avant toute télémétrie (`rate_limits: null`), puis après réception d’une télémétrie contenant des limites de débit valides (incluant des compteurs numériques et des champs sensibles simulés), puis après une télémétrie sans `rate_limits` et une nouvelle télémétrie mettant à jour `rate_limits` ; vérifier que `GET /api/v1/state` et `GET /api/v1/events` reflètent le dernier snapshot assaini sans aucun secret ni en-tête sensible.

**Acceptance Scenarios**:

1. **Given** un orchestrateur fraîchement démarré n’ayant encore reçu aucune donnée de limite de débit, **When** un client appelle `GET /api/v1/state`, **Then** la réponse contient `"rate_limits": null` tout en conservant tous les champs existants (`generated_at`, `counts`, `running`, `retrying`, `issues`, `agent_totals`, `metrics_by_agent`, `codex_totals`).
2. **Given** une tentative active émettant une mise à jour de métriques contenant un objet `rate_limits` non sensible (par exemple `{"primary": {"usedPercent": 25, "resetsAt": 1700000000}}`), **When** un client appelle `GET /api/v1/state` ou reçoit un événement SSE `state`, **Then** `"rate_limits"` reflète cet instantané et reste conservé lors des mises à jour ultérieures dépourvues de `rate_limits`, puis remplacé dès qu’un instantané plus récent arrive.
3. **Given** une mise à jour `rate_limits` contenant des champs ou en-têtes sensibles (par exemple `authorization`, `headers`, `api_key`, `access_token`, `cookie`, `secret`, `raw` ou des valeurs contenant `Bearer ...` / préfixes de jetons connus), **When** `GET /api/v1/state` ou `GET /api/v1/events` est consulté, **Then** les champs sensibles sont retirés, les motifs secrets dans les chaînes sont caviardés, aucun secret n’apparaît dans la réponse JSON et les compteurs de quotas légitimes (y compris les compteurs numériques nommés par exemple `remaining_tokens`) restent disponibles.

---

### User Story 3 - Exposer `session_id` et `state` sur les entrées `running` (Priority: P2)

Un opérateur ou un client de l’API JSON consulte `GET /api/v1/state` ou `GET /api/v1/{issue_identifier}` pour une tentative en cours et obtient immédiatement l’identifiant de session courant (`session_id`) ainsi que l’état tracker courant (`state`) du ticket, sans casser l’interface Solid existante.

**Why this priority**: `session_id` et `state` font partie de la forme recommandée par `SPEC.md` §13.7.2 pour relier les tentatives actives du tableau de bord aux journaux structurés et à l’état courant du ticket dans le tracker.

**Independent Test**: Lancer une tentative sur un ticket, inspecter `GET /api/v1/state` (`running[0]`) et `GET /api/v1/{issue_identifier}` (`running`) avant et après le démarrage de session (`session_id` passant de `null` à l’identifiant effectif) ainsi qu’après une mise à jour de l’état du ticket dans le tracker (`state`), tout en vérifiant la conservation intégrale des champs existants et la compatibilité des tests Solid.

**Acceptance Scenarios**:

1. **Given** une tentative lancée dont la session d’agent n’a pas encore émis son identifiant de session, **When** un client interroge `GET /api/v1/state` et `GET /api/v1/{issue_identifier}`, **Then** l’entrée `running` expose `"session_id": null` et `"state"` égal à l’état courant du ticket dans le tracker.
2. **Given** la même tentative une fois la session d’agent démarrée avec un `session_id`, **When** un client interroge `GET /api/v1/state` et `GET /api/v1/{issue_identifier}`, **Then** l’entrée `running` expose ce `"session_id"` (chaîne non vide) ainsi que `"state"` à jour, tout en conservant tous les champs existants (`agent_kind`, `attempt`, `turn_count`, `started_at`, `seconds_running`, `tokens`, `phase`, etc.).
3. **Given** un ticket actif dont l’état dans le tracker évolue lors d’un cycle de réconciliation, **When** l’orchestrateur rafraîchit ce ticket, **Then** `"state"` sur l’entrée `running` de `GET /api/v1/state` et `GET /api/v1/{issue_identifier}` reflète le nouvel état courant du ticket.

---

### Edge Cases

- Que se passe-t-il si un client envoie `GET /api/v1/refresh` alors que la route dynamique `GET /api/v1/{identifier}` existe ? La route statique `/api/v1/refresh` prime et renvoie `405 Method Not Allowed` (avec `Allow: POST` et une enveloppe JSON d’erreur) au lieu d’un `404 issue_not_found`.
- Que se passe-t-il si plusieurs requêtes `POST /api/v1/refresh` arrivent en même temps pendant que l’orchestrateur exécute un cycle de rafraîchissement lent ? La première renvoie `coalesced: false` et déclenche le cycle ; les requêtes concurrentes suivantes renvoient immédiatement `202 Accepted` avec `coalesced: true` sans bloquer sur les appels réseau du tracker ni empiler de cycles superflus.
- Que se passe-t-il si l’envoi de la commande `Refresh` échoue parce que l’orchestrateur vient de s’arrêter ? Le verrou de coalescing est libéré proprement et l’appelant reçoit `503 Service Unavailable`.
- Que se passe-t-il si un objet `rate_limits` reçu ne contient exclusivement que des champs sensibles ou bruts retirés par l’assainissement ? L’API expose `"rate_limits": null` plutôt qu’un objet vide ou des données sensibles.
- Que se passe-t-il si `WORKFLOW.md` a été modifié avant un `POST /api/v1/refresh` ? Le cycle immédiat recharge d’abord `WORKFLOW.md` (comme un tick périodique) avant d’exécuter la réconciliation et le sondage ; en cas d’erreur de workflow, la réconciliation s’exécute tout de même et le dispatch reste bloqué.
- Que se passe-t-il si le tableau de bord Solid existant consomme `GET /api/v1/state`, `GET /api/v1/events` et `GET /api/v1/{issue_identifier}` avec ces nouveaux champs ? L’interface Solid continue de fonctionner sans régression, tous les champs historiques étant préservés à l’identique.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le serveur HTTP local (lié exclusivement à `127.0.0.1`) DOIT exposer `POST /api/v1/refresh` et renvoyer `405 Method Not Allowed` (incluant `Allow: POST`, `Cache-Control: no-store` et une enveloppe JSON `{"error":{"code":"method_not_allowed","message":...}}`) pour toute autre méthode HTTP sur `/api/v1/refresh` sans jamais interpréter `refresh` comme un `issue_identifier`.
- **FR-002**: `POST /api/v1/refresh` DOIT appliquer exactement la même vérification same-origin et hôte local que `POST /api/v1/{issue_identifier}/retry`, et rejeter toute requête non conforme avec `403 Forbidden` dans l’enveloppe JSON `{"error":{"code":"forbidden_origin","message":...}}` avant toute interaction avec l’orchestrateur.
- **FR-003**: `POST /api/v1/refresh` DOIT accepter un corps vide (ou composé uniquement d’espaces blancs) ainsi que `{}` (objet JSON vide) dans une limite de taille bornée (1 024 octets), et DOIT rejeter tout JSON invalide, non-objet, contenant des champs inconnus ou dépassant cette limite avec `400 Bad Request` dans l’enveloppe JSON `{"error":{"code":"invalid_request","message":...}}`.
- **FR-004**: `POST /api/v1/refresh` DOIT déclencher dans l’orchestrateur un réveil immédiat du cycle complet (rechargement du workflow, réconciliation des tentatives actives et sondage/dispatch du tracker) via le canal `OperatorCommand`, avec coalescing des demandes concurrentes ou déjà en attente/en cours.
- **FR-005**: Lorsque la demande `POST /api/v1/refresh` est acceptée, la réponse DOIT retourner `202 Accepted`, `Cache-Control: no-store` et le corps JSON `{"queued": true, "coalesced": <bool>, "requested_at": "<RFC3339>", "operations": ["poll", "reconcile"]}`, où `coalesced` vaut `false` pour la demande qui déclenche le cycle et `true` pour les demandes fusionnées pendant que ce cycle est en attente ou en cours.
- **FR-006**: Lorsque le canal de commandes de l’orchestrateur est absent ou fermé, `POST /api/v1/refresh` DOIT retourner `503 Service Unavailable` dans l’enveloppe JSON `{"error":{"code":"orchestrator_unavailable","message":...}}`.
- **FR-007**: `GET /api/v1/state` et les événements SSE `state` de `GET /api/v1/events` DOIVENT exposer le champ racine `"rate_limits"`, valant `null` tant qu’aucune limite de débit non vide et non secrète n’a été observée, ou le dernier instantané JSON assaini aligné sur le suivi de l’orchestrateur.
- **FR-008**: L’exposition de `"rate_limits"` DOIT retirer récursivement tout champ ou en-tête sensible (notamment `authorization`, `proxy-authorization`, `headers`, `header`, `cookie`, `set-cookie`, `secret`, `password`, `credential`, `api_key`, `private_key`, `raw`, ainsi que toute clé contenant `token` associée à une chaîne) et caviarder les motifs de secrets dans les valeurs textuelles conformément à `SPEC.md` §15.3, tout en préservant les métriques de quotas non sensibles (y compris les compteurs numériques tels que `usedPercent`, `resetsAt`, `remaining_tokens`).
- **FR-009**: Chaque entrée de `running[]` dans `GET /api/v1/state` (et `GET /api/v1/events`) ainsi que l’objet `running` dans `GET /api/v1/{issue_identifier}` DOIVENT exposer `"session_id"` (`string | null`, `null` avant démarrage de session) et `"state"` (`string`, état courant du ticket dans le tracker, débarrassé des espaces superflus aux extrémités).
- **FR-010**: L’ensemble des champs et comportements existants de `GET /api/v1/state`, `GET /api/v1/events`, `GET /api/v1/{issue_identifier}` et `POST /api/v1/{issue_identifier}/retry` (`agent_totals`, `metrics_by_agent`, `codex_totals`, `issues`, `retryable`, `activity`, `last_turn_summary`, `git`, etc.) DOIT rester intégralement rétrocompatible avec l’interface Solid du tableau de bord.
- **FR-011**: Le contrat du tableau de bord sous `specs/` et la documentation `README.md` DOIVENT être mis à jour pour documenter `POST /api/v1/refresh`, `rate_limits`, `session_id` et `state`.

### Key Entities *(include if feature involves data)*

- **Commande de rafraîchissement opérateur (`Refresh`)**: Demande asynchrone transmise du serveur HTTP local vers l’orchestrateur pour déclencher immédiatement un cycle `reconcile` + `poll`, assortie d’un mécanisme de coalescing libéré automatiquement à la fin du cycle (ou en cas d’arrêt).
- **Instantané de limites de débit (`rate_limits`)**: Dernier objet JSON de limites de débit observé par l’orchestrateur auprès d’un agent, assaini de tout champ sensible, en-tête d’authentification ou motif secret avant exposition sur `/api/v1/state` et `/api/v1/events`.
- **Projection d’une tentative active (`running`)**: Représentation publique d’une tentative en cours incluant son identifiant de session (`session_id`, optionnel) et l’état courant du ticket dans le tracker (`state`), en plus des champs de suivi existants.

### Exigences Symphony couvertes

- **SPEC §13.3** — Interface d’instantané d’exécution exposant `running`, `retrying`, `codex_totals` et `rate_limits`.
- **SPEC §13.5** — Suivi du dernier payload `rate_limits` reçu dans les mises à jour d’agent.
- **SPEC §13.7.2** — API JSON REST locale (`/api/v1/*`) : `POST /api/v1/refresh` (`202 Accepted` avec `queued`, `coalesced`, `requested_at`, `operations`), `rate_limits` sur `GET /api/v1/state`, `session_id` et `state` sur les entrées `running`, enveloppes d’erreur JSON et `405 Method Not Allowed`.
- **SPEC §15.3** — Gestion des secrets : aucune exposition de jeton, identifiant secret ou en-tête d’authentification dans l’API HTTP.
- **SPEC §17.6 & §18.2** — Validation de l’observabilité et conformité de l’extension HTTP optionnelle.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Un appel local `POST /api/v1/refresh` réveille immédiatement la réconciliation et le sondage de l’orchestrateur sans attendre `poll_interval`, retourne `202 Accepted` avec exactement les clés §13.7.2 (`queued`, `coalesced`, `requested_at`, `operations`), et coalesce 100 % des requêtes concurrentes ou reçues pendant qu’un rafraîchissement est déjà en attente ou en cours.
- **SC-002**: 100 % des cas d’erreur de `POST /api/v1/refresh` (requête cross-origin `403`, méthode non autorisée `405`, corps invalide ou inconnu `400`, canal orchestrateur indisponible `503`) sont couverts par des tests automatisés déterministes.
- **SC-003**: `GET /api/v1/state` et `GET /api/v1/events` exposent `rate_limits` (`null` initialement puis dernier instantané assaini) sans jamais fuiter aucun jeton, en-tête sensible ou champ secret testé, tout en préservant les compteurs de quotas légitimes.
- **SC-004**: `GET /api/v1/state` (`running[]`) et `GET /api/v1/{issue_identifier}` (`running`) exposent `session_id` (`null` avant démarrage puis identifiant actif) et `state` (état tracker courant mis à jour à la réconciliation) sans aucune régression sur les tests existants Rust et Solid.
- **SC-005**: Le contrat du tableau de bord sous `specs/` et `README.md` décrivent de façon cohérente `POST /api/v1/refresh`, `rate_limits`, `session_id` et `state`.

## Assumptions

- Le serveur HTTP reste strictement lié à `127.0.0.1` ; la protection de `POST /api/v1/refresh` réutilise intégralement `verify_same_origin` introduite en GH-69.
- L’interface Solid existante n’a pas besoin de nouveaux contrôles visuels dédiés dans ce ticket : seul le maintien de sa rétrocompatibilité totale est requis (les champs ajoutés sont purement additifs).
- `rate_limits` est assaini au niveau de la projection du tableau de bord sans modifier le format des journaux `session_metrics` existants.
- Les vérifications locales Cargo exécutent les cibles sans socket local indiquées par le workflow du dépôt ; la suite complète (incluant `github_contract`) s’exécute en CI (`nix.yml`).
