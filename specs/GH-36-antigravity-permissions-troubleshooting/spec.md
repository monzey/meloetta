# Spécification — Documenter les permissions headless Antigravity et le dépannage du tableau de bord (GH-36)

**Branche** : `meloetta/GH-36`

**Créée le** : 2026-12-13

**Statut** : Prête pour la planification

**Entrée** : Ticket GH-36 et [Symphony §10.5, §15.5](../../SPEC.md)

## Scénarios utilisateur et tests

### US1 — Configurer les permissions headless Antigravity (P1)

Un opérateur déploie Meloetta avec Antigravity (`agy`) et `github_publish` (et éventuellement `github_publish.review`). Il veut autoriser le pont de publication et les commandes nécessaires du projet dans `~/.gemini/antigravity-cli/settings.json` (ou via `/permissions`) sans accorder d’accès excessif ni subir de refus silencieux en mode headless.

**Pourquoi cette priorité** : Sans règles explicites adaptées au chemin absolu quoté de `meloetta agent-tool`, toute tentative headless Antigravity qui publie ou révise une PR échoue en `antigravity_permission_denied`.

**Test indépendant** : Suivre la section Antigravity de `README.md`, valider la syntaxe JSON de l’exemple `settings.json`, vérifier que la règle du pont matche les commandes réellement générées par Meloetta (chemin Nix emballé ou binaire fixe, socket temporaire et opérations du pont) et rejette les opérations hors périmètre.

**Scénarios d’acceptation** :

1. **Étant donné** un déploiement Meloetta sous Nix ou binaire statique avec publication GitHub active, **quand** l’opérateur consulte `README.md`, **alors** il trouve un exemple concret de `permissions.allow` pour `~/.gemini/antigravity-cli/settings.json` et la mention de `/permissions`, avec une règle compatible avec le chemin absolu quoté `'<chemin_meloetta>' agent-tool '<socket>' ...` limitée aux opérations du pont (`github_publish`, `github_review_feedback`, `github_handoff`) et aux chemins du déploiement.
2. **Étant donné** une opération hors périmètre (autre sous-commande `meloetta`, autre socket, autre outil ou autre binaire), **quand** l’opérateur lit la précision de périmètre, **alors** il sait que cette opération n’est pas couverte par la règle et reste soumise à la politique effective (`deny > ask > allow`, conformément à Symphony §10.5 et §15.5).
3. **Étant donné** un environnement Linux avec ou sans user namespaces (sandbox disponible ou non), **quand** l’opérateur ajuste `antigravity.mode`, `agentMode` et `toolPermission`, **alors** la documentation explique leur priorité, l’effet de l’indisponibilité du sandbox, l’ordre `deny > ask > allow`, le diagnostic d’un refus headless (y compris quand `agy` renvoie le code de sortie `0` avec refus sur `stderr`), ainsi que l’impact des sous-commandes du projet (`git`, `cargo`, etc.), wrappers (comme `rtk`) et préfixes d’environnement.

---

### US2 — Prévenir les blocages lors d’une bascule sur quota vers Antigravity (P2)

Un opérateur configure `agent.fallback: [antigravity]` derrière un agent principal tel que Codex. Il veut savoir avant la première saturation de quota qu’Antigravity doit disposer de ses permissions headless pour reprendre une tentative sans blocage immédiat.

**Pourquoi cette priorité** : Une bascule sur quota survient rarement et sans surveillance ; oublier les permissions headless transforme un repli attendu en blocage définitif `antigravity_permission_denied`.

**Test indépendant** : Lire la section de bascule sur quota de `README.md` et vérifier qu’elle rappelle explicitement le prérequis de permissions headless pour `fallback: [antigravity]` avec un renvoi vers l’exemple de configuration.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow configurant `antigravity` dans `agent.fallback`, **quand** l’opérateur consulte la section de reprise après épuisement de quota dans `README.md`, **alors** un rappel explicite indique de configurer au préalable les permissions headless Antigravity (et pointe vers la section dédiée) pour éviter un blocage immédiat au basculement.

---

### US3 — Dépanner les statuts fréquents du tableau de bord (P2)

Un opérateur observe un statut d’attente ou d’échec dans le tableau de bord local (`antigravity_permission_denied`, `agent_quota_wait`, `issue_refresh_failed` ou `max_failures_reached`) et veut identifier immédiatement la cause, le journal à consulter et l’action de reprise sans redémarrer Meloetta.

**Pourquoi cette priorité** : Ces quatre statuts sont les plus courants en exploitation ; un guide synthétique évite de fouiller dans le code ou de redémarrer inutilement le service.

**Test indépendant** : Ouvrir la section de dépannage de `README.md` et confronter chaque statut aux libellés du tableau de bord, aux noms d’événements de logs et aux mécanismes actuels de relance (`Détails`, `POST /api/v1/{issue_identifier}/retry`, `github_publish.blocked.label`, `agent.fallback`).

**Scénarios d’acceptation** :

1. **Étant donné** un ticket bloqué en `antigravity_permission_denied`, **quand** l’opérateur suit le guide de dépannage, **alors** il vérifie le diagnostic `stderr`, les règles explicites, le mode et `toolPermission`, retire éventuellement le label `github_publish.blocked.label` sur l’issue GitHub, puis relance depuis **Détails** ou `POST /api/v1/{issue_identifier}/retry`.
2. **Étant donné** un ticket en `agent_quota_wait`, **quand** l’opérateur suit le guide, **alors** il comprend que tous les agents configurés dans `agent.kind` / `agent.fallback` sont en cooldown et sait vérifier `agent.fallback` ainsi que les logs `agent_suspended`.
3. **Étant donné** un ticket en `issue_refresh_failed` (« Lecture du ticket impossible »), **quand** l’opérateur suit le guide, **alors** il identifie un échec d’appel API GitHub (réseau, token ou rate limit) et vérifie le champ `reason` dans les logs `refresh_failed`.
4. **Étant donné** un ticket bloqué en `max_failures_reached`, **quand** l’opérateur suit le guide, **alors** il comprend que le plafond `agent.max_consecutive_failures` est atteint, corrige la cause, retire l’éventuel label de blocage et relance via le tableau de bord ou `POST /api/v1/{issue_identifier}/retry`.

---

### Cas limites

- Sous Nix (`package.nix` avec `wrapProgram`), `std::env::current_exe()` pointe vers `/nix/store/<hash>-meloetta-<version>/bin/.meloetta-wrapped` (ou `bin/meloetta` sans wrapper) et change à chaque build ; une règle sans apostrophes (`command(meloetta)` ou `command(regex:.*meloetta agent-tool)`) ne matche pas.
- Lorsque le répertoire temporaire (`TMPDIR`) diffère de `/tmp`, le chemin du socket `'<tmpdir>/mlt-.../rpc'` doit refléter le répertoire effectif du déploiement.
- Lorsque `github_publish.review` est désactivé, seule l’opération `github_publish` est nécessaire ; les opérations `github_review_feedback` et `github_handoff` peuvent être omises de la règle.
- Sur un hôte Linux sans user namespaces non privilégiés, le sandbox terminal est indisponible : `auto` n’est pas disponible (repli sur `default` si non surchargé) et `proceed-in-sandbox` se comporte comme `request-review`.
- En mode headless, `agy` peut refuser une action (« soft-denied »), écrire l’avis sur `stderr` et terminer avec le code de sortie `0` ; Meloetta classe tout de même la tentative en `antigravity_permission_denied`.
- Un wrapper ou hook qui réécrit une commande (comme `rtk`) ou un préfixe d’environnement peut modifier le premier jeton évalué par la CLI et empêcher une règle `command(...)` de matcher.

## Exigences

### Exigences fonctionnelles

- **FR-001** : `README.md` DOIT fournir un exemple concret et syntaxiquement valide de configuration `permissions.allow` pour `~/.gemini/antigravity-cli/settings.json` et mentionner la gestion interactive via `/permissions` dans `agy`.
- **FR-002** : L’exemple `permissions.allow` DOIT inclure une règle pour `meloetta agent-tool` compatible avec le chemin absolu quoté généré par Meloetta (`'<chemin_meloetta>' agent-tool '<socket>' ...`), adaptée aux chemins du déploiement (notamment Nix et binaire installé) et limitée aux opérations nécessaires du pont (`github_publish`, `github_review_feedback`, `github_handoff`).
- **FR-003** : `README.md` DOIT préciser le périmètre exact accordé par la règle du pont et indiquer explicitement que toute opération hors de ce périmètre (autre sous-commande, autre socket, autre outil, autre binaire ou construction shell non couverte) reste soumise à la politique prévue (`deny > ask > allow`, Symphony §10.5 et §15.5).
- **FR-004** : `README.md` DOIT expliquer le rôle et l’interaction d’`antigravity.mode` (livré par GH-67), `agentMode`, `toolPermission`, la sélection automatique `auto` vs `default` depuis `agy` v1.5.7, le comportement d’`accept-edits`, l’effet de l’indisponibilité du sandbox Linux (user namespaces), la priorité `deny > ask > allow` et le diagnostic d’un refus headless y compris avec un code de sortie `0`.
- **FR-005** : `README.md` DOIT inclure une note et des exemples ciblés sur les sous-commandes requises par le projet (`git`, `cargo`, etc.), ainsi que sur l’effet des wrappers ou hooks qui réécrivent une commande (comme `rtk`) et des préfixes d’environnement sur la correspondance des règles.
- **FR-006** : La section de bascule sur quota (`Reprendre un ticket après épuisement d’un quota`) de `README.md` DOIT rappeler le prérequis de permissions headless pour `fallback: [antigravity]` afin d’éviter un blocage immédiat au basculement, avec un lien vers la section de permissions Antigravity.
- **FR-007** : `README.md` DOIT ajouter une courte section de dépannage du tableau de bord couvrant `antigravity_permission_denied`, `agent_quota_wait`, `issue_refresh_failed` (« Lecture du ticket impossible ») et `max_failures_reached`, avec pour chaque statut sa cause, les journaux ou champs à vérifier (`stderr`, `agent_suspended`, `refresh_failed` / `reason`) et l’action attendue (**Détails**, `POST /api/v1/{issue_identifier}/retry`, retrait éventuel de `github_publish.blocked.label`, vérification de `agent.fallback`).

### Entités clés

- **Configuration des permissions Antigravity** : Fichier `~/.gemini/antigravity-cli/settings.json` regroupant `agentMode`, `toolPermission` et `permissions` (`allow`, `ask`, `deny`).
- **Commande du pont de publication** : Invocation `'<chemin_meloetta>' agent-tool '<socket>' <outil> '<JSON>'` générée par Meloetta pour chaque tentative Antigravity avec publication active.
- **Statuts de dépannage du tableau de bord** : Motifs normalisés (`antigravity_permission_denied`, `agent_quota_wait`, `issue_refresh_failed`, `max_failures_reached`) associés à leurs libellés UI, journaux structurés et actions de reprise.

## Critères de réussite

### Résultats mesurables

- **SC-001** : L’exemple JSON `settings.json` dans `README.md` se parse sans erreur et ses expressions régulières `command(regex:...)` matchent exactement les commandes `meloetta agent-tool` valides du déploiement (chemins absolus quotés Nix ou binaire local, socket `mlt-*/rpc`, opérations du pont) et rejettent 100 % des commandes hors périmètre testées.
- **SC-002** : Tous les critères d’acceptation de GH-36 (permissions headless, `agentMode`/`toolPermission`/`antigravity.mode`, sandbox Linux, `deny > ask > allow`, diagnostic exit `0`, sous-commandes/wrappers/préfixes, rappel `fallback: [antigravity]` et les 4 statuts de dépannage) sont présents et cohérents avec le code source (`src/adapters/publication.rs`, `src/adapters/antigravity.rs`, `src/orchestrator.rs`, `dashboard/src/labels.js`).
- **SC-003** : Toutes les ancres internes ajoutées ou référencées dans `README.md` résolvent vers des titres existants et la suite de tests Cargo locale prescrite passe intégralement sans régression.

## Hypothèses

- Le ticket porte exclusivement sur la documentation opérationnelle dans `README.md` (plus les artefacts Spec Kit du ticket) ; aucun comportement d’exécution de Meloetta n’est modifié.
- GH-67 (`antigravity.mode` et `antigravity.model`), GH-69 (relance depuis **Détails** et `POST /api/v1/{issue_identifier}/retry`), GH-70 (`github_publish.blocked.label`) et GH-71 (`agent.max_consecutive_failures`) sont déjà livrés sur `main`.
- Les liens externes vers la documentation officielle d’Antigravity (`https://antigravity.google/docs/agent-permissions/#execution-modes-and-the-terminal-sandbox` et `https://antigravity.google/docs/cli/headless/#permissions-in-headless-mode`) correspondent aux URL citées dans le ticket.
