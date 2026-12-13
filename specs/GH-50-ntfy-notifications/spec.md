# Spécification — Notifications de publication et de revue de PR via ntfy (GH-50)

**Branche de publication** : `meloetta/GH-50`

**Créée le** : 2026-12-13

**Statut** : Prête pour la planification

**Entrée** : GH-50 — Ajouter des notifications de publication et de revue de PR via ntfy

## Scénarios utilisateur et tests *(obligatoire)*

### US1 — Recevoir une notification lors de la publication et de la mise en revue d’une PR (Priorité : P1)

Un opérateur exécute Meloetta en arrière-plan (en local ou sur un VPS) sans garder le tableau de bord ouvert. Dès qu’une PR est publiée (ou actualisée sur un nouveau commit) puis lorsque la CI réussit et que la PR est prête pour revue, l’opérateur veut recevoir une notification concise sur son topic `ntfy` avec un titre lisible et un lien direct cliquable vers la PR, sans recevoir de doublon en cas de rejeu pour le même commit.

**Pourquoi cette priorité** : C’est le besoin principal du ticket : alerter l’opérateur aux deux transitions clés de livraison (`pr_published` et `review_ready`), actives par défaut dès que `ntfy` est configuré.

**Test indépendant** : Configurer `notifications.ntfy` avec une URL de topic (et un jeton optionnel), publier une PR puis la passer prête pour revue (en direct ou via le suivi CI en arrière-plan), et vérifier que deux notifications distinctes (`pr_published` puis `review_ready`) sont émises avec le titre, le lien cliquable vers la PR, le corps concis et l’authentification Bearer si un jeton est fourni, sans doublon lors d’un rejeu sur le même commit.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow configuré avec `notifications.ntfy` (événements par défaut), **quand** une PR est publiée ou actualisée sur un nouveau SHA, **alors** Meloetta émet une notification `pr_published` comportant un titre concis (`<IDENTIFIANT> — PR publiée`), un lien cliquable vers la PR, un corps court (titre du ticket et SHA abrégé) et l’en-tête d’authentification Bearer si un jeton est configuré.
2. **Étant donné** une PR déjà notifiée en `pr_published` pour un couple `(issue_id, commit)`, **quand** la CI réussit, que la PR est marquée prête pour revue et que le label de routage est retiré (en direct ou via le suivi en arrière-plan), **alors** Meloetta émet une notification `review_ready` pour ce même commit avec un titre concis (`<IDENTIFIANT> — PR prête pour revue`) et un lien cliquable vers la PR.
3. **Étant donné** une notification `pr_published` ou `review_ready` déjà émise pour un couple `(issue_id, commit)`, **quand** le même type d’événement est rejoué pour le même `(issue_id, commit)`, **alors** aucun doublon n’est émis.
4. **Étant donné** une nouvelle révision publiée sur un nouveau SHA pour le même ticket, **quand** `pr_published` puis `review_ready` surviennent sur ce nouveau SHA, **alors** de nouvelles notifications sont émises.

---

### US2 — Activer des alertes opérationnelles optionnelles (`ci_failed`, `attempt_failed`, `quota_wait`) (Priorité : P2)

Un opérateur souhaitant être prévenu des blocages ou incidents sans surveiller les journaux peut activer sélectivement les événements optionnels `ci_failed`, `attempt_failed` et `quota_wait` dans la configuration de notification.

**Pourquoi cette priorité** : Ces alertes complètent la visibilité opérateur sur les échecs CI, les échecs définitifs (y compris le plafond d’échecs consécutifs) et l’épuisement global des quotas tout en restant désactivées par défaut pour éviter le bruit.

**Test indépendant** : Ajouter `ci_failed`, `attempt_failed` et `quota_wait` à `notifications.ntfy.events`, déclencher respectivement un échec définitif de CI suivie, un échec définitif de ticket (incluant un blocage de revue et l’atteinte du plafond d’échecs consécutifs) et une suspension simultanée de tous les agents configurés avec un ticket en attente, et vérifier que chaque notification est émise avec les métadonnées attendues et dédupliquée par échéance pour `quota_wait`.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow configuré avec `notifications.ntfy` sans champ `events`, **quand** `ci_failed`, `attempt_failed` ou `quota_wait` survient, **alors** aucune notification n’est envoyée pour ces événements.
2. **Étant donné** `ci_failed` présent dans `events`, **quand** la vérification CI suivie conclut à un échec définitif, **alors** Meloetta émet une notification `ci_failed` avec le titre `<IDENTIFIANT> — CI en échec`, le lien cliquable vers le run CI (ou la PR à défaut) et un corps court mentionnant le titre du ticket et le SHA abrégé.
3. **Étant donné** `attempt_failed` présent dans `events`, **quand** un ticket bascule en échec définitif (erreur permanente d’exécution/préparation/prompt, blocage de revue ou atteinte du plafond d’échecs consécutifs), **alors** Meloetta émet une notification `attempt_failed` avec le titre `<IDENTIFIANT> — Échec définitif`, le lien cliquable vers le ticket (ou la PR à défaut) et le motif concis.
4. **Étant donné** `quota_wait` présent dans `events`, **quand** tous les agents configurés sont suspendus pour quota épuisé et qu’au moins un ticket attend, **alors** Meloetta émet une notification `quota_wait` avec le titre `Meloetta — Quotas épuisés` et la prochaine échéance annoncée ; les cycles de sondage suivants partageant la même échéance ne produisent pas de doublon, tandis qu’une nouvelle échéance déclenche une nouvelle notification.

---

### US3 — Configuration optionnelle, validation, confidentialité et rechargement à chaud (Priorité : P1)

Un opérateur configure la section top-level `notifications` dans `WORKFLOW.md` via des références d’environnement (`$VAR_NAME`), peut modifier ou désactiver les notifications à chaud sans redémarrer, et s’assure que les secrets de notification ne fuient jamais vers les hooks workspace, les sous-processus d’agents ni les journaux.

**Pourquoi cette priorité** : La sécurité des identifiants, la validation stricte et l’absence de régression sur les workflows existants sont indispensables avant tout déploiement sur un poste ou un VPS.

**Test indépendant** : Charger des workflows sans `notifications`, avec des réglages valides (`$VAR_NAME` et valeurs directes) et invalides, recharger à chaud une configuration valide puis invalide, et vérifier que les variables d’environnement déclarées sont absentes des hooks workspace et des quatre agents pris en charge, et que les diagnostics expurgent le jeton et l’URL complète du topic.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow sans section `notifications` (ou sans fournisseur activé), **quand** Meloetta démarre et traite des tickets, **alors** aucune notification n’est envoyée et aucun prérequis supplémentaire n’est exigé.
2. **Étant donné** un workflow avec une configuration `notifications.ntfy` invalide (champ inconnu, URL absente ou non HTTP(S), variable `$VAR` absente/vide pour `url`, nom d’événement inconnu, `timeout_ms` nul ou négatif), **quand** le workflow est chargé au démarrage, **alors** le démarrage est rejeté avec un message explicite sans divulguer de secret ; **quand** il est rechargé à chaud, **alors** la modification est rejetée et la dernière configuration valide reste active.
3. **Étant donné** un workflow valide modifié à chaud (changement d’URL, de jeton, d’événements, de délai ou suppression de `notifications`), **quand** un événement survient ensuite, **alors** la nouvelle configuration s’applique immédiatement aux notifications suivantes.
4. **Étant donné** des variables `$VAR_NAME` déclarées dans `notifications.ntfy.url` et `notifications.ntfy.token`, **quand** un hook workspace ou l’un des quatre agents (`codex`, `antigravity`, `grok`, `claude`) est lancé, **alors** ces variables sont absentes de l’environnement du sous-processus.

---

### US4 — Envoi asynchrone non bloquant, résilience et protection contre la saturation (Priorité : P1)

Une panne du serveur `ntfy`, un dépassement de délai ou une rafale de notifications ne doit jamais ralentir, bloquer ni faire échouer l’orchestration, les relances ou la remise en revue des tickets.

**Pourquoi cette priorité** : Conformément au rôle d’observabilité défini dans Symphony (§13.2), la fiabilité du cœur d’orchestration prime toujours sur la remise d’une notification.

**Test indépendant** : Injecter un notificateur bloqué, lent ou en erreur (HTTP 500, erreur réseau contenant l’URL complète, délai dépassé) et vérifier que le cycle d’orchestration progresse immédiatement, que les notifications excédentaires au-delà de la capacité bornée sont abandonnées sans attendre avec un avertissement structuré, et que les échecs journalisent `event = "notification_failed"` avec un motif expurgé de tout jeton et de toute URL complète de topic.

**Scénarios d’acceptation** :

1. **Étant donné** une file de notifications saturée par des envois lents ou bloqués, **quand** de nouvelles notifications sont émises, **alors** les notifications excédentaires sont abandonnées immédiatement sans attendre de place, un avertissement structuré est émis et l’orchestrateur poursuit ses cycles sans blocage.
2. **Étant donné** une erreur réseau, une réponse HTTP non réussie ou un dépassement du délai maximal (`timeout_ms`), **quand** l’envoi échoue, **alors** un avertissement structuré `event = "notification_failed"` est journalisé avec un motif expurgé (excluant le jeton et l’URL complète du topic) ainsi que `issue_id` et `issue_identifier` pour les événements liés à un ticket, et l’orchestration continue normalement.

---

### Cas limites

- Si `notifications` est présent mais vide (`notifications: {}`) ou `notifications.ntfy` est nul (`null`), aucun fournisseur n’est activé et aucune erreur n’est levée.
- Si `notifications.ntfy.token` référence une variable `$VAR` absente ou vide, la variable est traitée comme manquante (aucun en-tête `Authorization` n’est envoyé) tout en continuant d’exclure son nom de variable de l’environnement des hooks et des agents.
- Si `notifications.ntfy.url` référence une variable `$VAR` absente, vide ou résolue en URL non HTTP(S), la configuration est rejetée sans inclure la valeur dans le message d’erreur.
- Si l’URL du topic contient des identifiants intégrés (`https://user:pass@host/topic`) ou si la bibliothèque HTTP inclut l’URL complète dans son message d’erreur, les diagnostics expurgent entièrement l’URL, le chemin du topic, les identifiants intégrés et le jeton.
- Si le titre d’un ticket contient des caractères de contrôle, des sauts de ligne ou des chaînes ressemblant à des secrets, le texte envoyé dans les en-têtes et le corps est assaini et borné ; aucune sortie brute d’agent ni contenu de diff n’est inclus.
- Pendant l’arrêt gracieux du service (`shutdown`), les tentatives annulées ne déclenchent pas de notification `attempt_failed`.
- Lors d’un rechargement à chaud changeant de périmètre tracker (`tracker.provider.repository`), l’état de déduplication des notifications est réinitialisé avec l’état du périmètre précédent.
- Les événements `pr_published` et `review_ready` partagent le même SHA mais possèdent des clés de déduplication distinctes par type d’événement.

## Exigences *(obligatoire)*

### Exigences fonctionnelles

- **FR-001** : Le fichier `WORKFLOW.md` DOIT accepter une section top-level optionnelle `notifications` (distincte de `hooks`, qui reste inchangée) prenant en charge un fournisseur `ntfy` doté des champs `url` (obligatoire si `ntfy` est présent), `token` (optionnel), `events` (optionnel, défaut `[pr_published, review_ready]`) et `timeout_ms` (optionnel, défaut `10000`).
- **FR-002** : Sans section `notifications` (ou sans fournisseur activé), Meloetta NE DOIT envoyer aucune notification ni exiger aucun prérequis supplémentaire.
- **FR-003** : La validation du workflow DOIT rejeter les champs inconnus dans `notifications` et `notifications.ntfy`, les noms d’événements inconnus (seuls `pr_published`, `review_ready`, `ci_failed`, `attempt_failed` et `quota_wait` sont acceptés), les délais `timeout_ms <= 0`, les références `$VAR` mal formées, les chaînes vides et toute URL qui n’est pas une URL HTTP(S) valide avec un hôte et un chemin de topic non vide.
- **FR-004** : Les champs `url` et `token` de `notifications.ntfy` DOIVENT résoudre les références `$VAR_NAME` ; une variable d’environnement absente ou vide est traitée comme manquante (erreur de validation pour `url`, absence d’authentification Bearer pour `token`).
- **FR-005** : Les modifications valides de `notifications` dans `WORKFLOW.md` DOIVENT s’appliquer à chaud aux notifications suivantes sans redémarrage ; une modification invalide DOIT être rejetée en conservant la dernière configuration valide.
- **FR-006** : Toutes les variables d’environnement déclarées par référence `$VAR_NAME` dans `notifications` DOIVENT être retirées de l’environnement des hooks workspace et des sous-processus de tous les agents pris en charge (`codex`, `antigravity`, `grok`, `claude`).
- **FR-007** : Le cœur d’orchestration DOIT utiliser une interface interne de notification découplée et un type d’événement normalisé portant `kind`, `issue_id`, `issue_identifier`, `issue_title`, `issue_url` (optionnel), `pull_url` (optionnel), `commit` (optionnel), `run_url` (optionnel), `reason` (optionnel) et `due_at` (optionnel), sans exposer aucun type ni en-tête propre à `ntfy`.
- **FR-008** : L’orchestrateur DOIT émettre `pr_published` lors de la publication ou de l’actualisation d’une PR sur un nouveau SHA (publication avec suivi de revue ou remise directe `HandedOff`) et `review_ready` lorsque la PR est marquée prête pour revue et le label retiré (en direct ou via le suivi CI en arrière-plan), chaque type d’événement étant dédupliqué indépendamment par `(issue_id, commit)`.
- **FR-009** : L’orchestrateur DOIT émettre les événements optionnels (désactivés par défaut, actifs seulement s’ils figurent dans la configuration) : `ci_failed` lors d’un échec définitif de vérification CI suivie (avec le lien du run CI si disponible), `attempt_failed` lors de toute bascule en échec définitif d’un ticket (erreur permanente d’exécution/préparation/prompt, blocage de revue ou plafond d’échecs consécutifs atteint) avec le motif concis et l’URL du ticket (ou de la PR), et `quota_wait` lorsque tous les agents configurés sont suspendus pour quota épuisé et qu’au moins un ticket attend, avec la prochaine échéance annoncée et déduplication par échéance.
- **FR-010** : La remise des notifications DOIT être asynchrone, non bloquante, bornée en délai (`timeout_ms`) et bornée en nombre d’envois en attente ou en vol ; en cas de saturation, les notifications excédentaires DOIVENT être abandonnées sans attendre avec un avertissement structuré.
- **FR-011** : Les échecs réseau, les réponses HTTP non réussies et les délais dépassés DOIVENT produire un avertissement structuré `event = "notification_failed"` contenant un motif expurgé (excluant tout jeton, identifiant d’URL et URL complète du topic), ainsi que `issue_id` et `issue_identifier` pour les événements liés à un ticket, sans interrompre ni retarder l’orchestration.
- **FR-012** : L’adaptateur `ntfy` DOIT envoyer une requête HTTP `POST` vers l’URL du topic configurée avec un en-tête `Title` concis, un en-tête `Click` pointant vers le lien pertinent (`pull_url` pour `pr_published`/`review_ready`, `run_url` ou `pull_url` pour `ci_failed`, `issue_url` ou `pull_url` pour `attempt_failed`), l’en-tête `Authorization: Bearer <token>` si un jeton est configuré, et un corps texte court exempt de secrets, de sorties brutes d’agent et de contenu de diff.
- **FR-013** : Le schéma YAML, les valeurs par défaut, les règles de validation, le rechargement à chaud, la politique de confidentialité, la politique de saturation et un exemple `ntfy` DOIVENT être documentés dans `README.md` et dans un contrat dédié sous `specs/`.

### Entités clés

- **Configuration de notifications (`NotificationsSettings` / `NtfySettings`)** : Extension top-level optionnelle du workflow définissant le fournisseur actif, son point de terminaison résolu, son jeton optionnel, la liste des types d’événements souscrits, son délai maximal et les noms de variables d’environnement sensibles à exclure des sous-processus.
- **Événement de notification normalisé (`NotificationEvent`)** : Représentation interne indépendante du fournisseur décrivant une transition clé (`NotificationKind`) et son contexte minimal sûr (identifiants et titre du ticket, liens pertinents, SHA de commit, motif concis ou échéance).
- **Notificateur interne (`Notifier`)** : Abstraction utilisée par l’orchestrateur pour vérifier la souscription d’un type d’événement et déclencher l’envoi asynchrone sans connaître le protocole cible.
- **État de déduplication et file bornée** : Mécanisme côté orchestrateur empêchant les doublons par `(kind, issue_id, commit)` pour la publication/revue et par `due_at` pour l’attente de quota, et limitant strictement le nombre d’envois en attente ou en vol.

## Critères de réussite *(obligatoire)*

### Résultats mesurables

- **SC-001** : Avec `notifications.ntfy` configuré, 100 % des transitions `pr_published` et `review_ready` (en direct ou via suivi arrière-plan) produisent la requête `ntfy` conforme (`POST`, `Title`, `Click`, corps concis, et `Authorization: Bearer` lorsqu’un jeton est fourni).
- **SC-002** : Pour un même couple `(issue_id, commit)`, `pr_published` et `review_ready` peuvent chacun être émis une fois, 0 doublon n’est produit lors d’un rejeu du même type d’événement, et 100 % des nouveaux SHA déclenchent une nouvelle notification.
- **SC-003** : Par défaut, 0 notification n’est émise pour `ci_failed`, `attempt_failed` et `quota_wait` ; lorsqu’ils sont ajoutés à `events`, 100 % de ces transitions déclenchent la notification attendue (avec 0 doublon sur une même échéance `quota_wait`).
- **SC-004** : En situation de saturation, d’erreur HTTP, d’erreur réseau ou de délai dépassé, le cycle d’orchestration progresse sans attente bloquante sur les envois et émet des avertissements structurés exempts à 100 % du jeton et de l’URL complète du topic.
- **SC-005** : 0 variable d’environnement de notification déclarée n’est exposée dans les hooks workspace ni dans l’environnement des quatre agents (`codex`, `antigravity`, `grok`, `claude`).

## Hypothèses et conformité

- Aucune nouvelle dépendance structurante n’est ajoutée : l’adaptateur `ntfy` réutilise le client HTTP déjà présent dans le projet (`reqwest`).
- Les redirections HTTP sont désactivées pour l’adaptateur `ntfy` afin d’éviter toute fuite de l’en-tête `Authorization` vers un autre hôte.
- Les notifications étant une couche d’observabilité best-effort (§13.2), la déduplication reste en mémoire sur la durée de vie du processus et ne bloque pas l’arrêt gracieux du service.
- Exigences [Symphony](../../SPEC.md) couvertes : §3.2 (couche d’observabilité distincte du cœur d’orchestration), §5.3 (extensions top-level documentées de `WORKFLOW.md`, sans modifier `hooks` §5.3.4), §5.5 (validation du workflow), §6.2 (rechargement dynamique et conservation de la dernière configuration valide), §13.1–§13.2 (journalisation structurée et tolérance aux pannes des sorties d’observabilité), §13.7 (non-blocage de l’orchestration), §15.3 (gestion des secrets, résolution `$VAR` et exclusion des variables sensibles des sous-processus).
