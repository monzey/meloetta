# Recherche technique — Notifications ntfy (GH-50)

## Décisions d’architecture

### 1. Schéma YAML top-level `notifications` et résolution `$VAR_NAME`
- **Décision** : Ajouter un champ optionnel `notifications: Option<NotificationsSettings>` sur `Settings` dans `src/workflow.rs`, avec `#[serde(default, deny_unknown_fields)]` sur `NotificationsSettings` et `NtfySettings`. `hooks` reste strictement inchangé.
- **Justification** : Conforme à Symphony §5.3 (extensions top-level documentées, clés inconnues rejetées dans les sections gérées par Meloetta) et §5.3.4 (`hooks` dédié au cycle de vie des workspaces). La section étant optionnelle et `ntfy` étant optionnel dans `notifications`, tout workflow existant continue de fonctionner sans changement.
- **Validation et résolution** :
  - `Workflow::parse` valide la structure, les types, `timeout_ms > 0`, les noms d’événements connus (`pr_published`, `review_ready`, `ci_failed`, `attempt_failed`, `quota_wait`), la syntaxe des références `$VAR_NAME` (`[A-Za-z_][A-Za-z0-9_]*`) et la validité d’une URL littérale (schéma `http` ou `https`, hôte non vide, chemin de topic non vide, sans caractères de contrôle).
  - `NtfySettings::resolve` / `resolve_with` résout les références `$VAR_NAME` pour `url` et `token` à l’initialisation et au rechargement à chaud (`configure`), en traitant toute variable absente ou blanche comme manquante (erreur de validation sans divulguer de valeur pour `url`, `None` sans en-tête `Authorization` pour `token`).
- **Alternatives écartées** :
  - Utiliser `hooks` pour exécuter `curl` : écarté car `hooks` est dédié aux workspaces (§5.3.4), ne couvre pas les événements orchestrateur (`review_ready`, `ci_failed`, `quota_wait`), expose les secrets au shell et dépend d’outils externes sur VPS/Nix.
  - Résoudre les variables d’environnement dans `Workflow::parse` : écarté pour rester cohérent avec `tracker.provider.token` (dont la présence en environnement est vérifiée au preflight/rechargement afin que `Workflow::parse` reste pur et déterministe en test).

### 2. Interface interne `Notifier` et découplage du cœur d’orchestration
- **Décision** : Définir `NotificationKind` dans `src/workflow.rs` (réexporté depuis `src/orchestrator.rs`, à l’image de `AgentKind`), et définir `NotificationEvent` + le trait objet-sûr `Notifier` (`Arc<dyn Notifier>`) dans `src/orchestrator/notifications.rs`. Conserver les constructeurs existants `Orchestrator::new` et `Orchestrator::from_workflow` intacts, et ajouter `Orchestrator::with_notifier`, `Orchestrator::with_notification_capacity` et `Orchestrator::from_workflow_with_notifier`.
- **Justification** : Conforme au principe IV de la constitution (*Indépendance des intégrations*). Aucun type, en-tête ni URL `ntfy` n’apparaît dans `src/orchestrator.rs`. L’utilisation d’un objet de trait `Option<Arc<dyn Notifier>>` permet de changer de fournisseur ou d’activer/désactiver les notifications à chaud lors d’un rechargement de `WORKFLOW.md` sans ajouter de paramètre de type générique à `Orchestrator<T, A>` et sans casser les tests existants.
- **Alternatives écartées** :
  - Ajouter un 3e paramètre générique `Orchestrator<T, A, N>` : alourdirait 36+ appels existants et compliquerait le support futur de plusieurs fournisseurs ou la désactivation dynamique.

### 3. File asynchrone bornée, ordre FIFO et politique de saturation
- **Décision** : Utiliser un `Arc<tokio::sync::Semaphore>` initialisé à `DEFAULT_NOTIFICATION_CAPACITY = 32` (configurable en test via `with_notification_capacity`) combiné à un canal `mpsc::unbounded_channel` et une tâche worker FIFO lancée paresseusement lors du premier envoi dans un runtime Tokio.
- **Justification** :
  - Le sémaphore borne exactement la somme des notifications en attente et en vol à `capacity`, sans condition de course entre le remplissage du tampon et l’ordonnancement du worker.
  - En cas de saturation (`try_acquire_owned` échoue), l’orchestrateur abandonne immédiatement la notification excédentaire avec un avertissement structuré (`event = "notification_dropped"`, `reason = "notification_queue_full"`) sans jamais bloquer.
  - Le worker unique garantit l’ordre FIFO (ex. `pr_published` avant `review_ready` pour un même ticket) et applique un `tokio::time::timeout` autour de `notifier.notify(event)`.
  - À la destruction de `Orchestrator`, l’émetteur est libéré et le worker se termine proprement.
- **Alternatives écartées** :
  - `tokio::spawn` illimité par notification : non borné, risque de réordonner `pr_published` et `review_ready`.
  - Canal borné avec `.send().await` : bloquerait la boucle d’orchestration en cas de panne `ntfy`, contraire à §13.2 et §13.7.

### 4. Adaptateur `ntfy` sur `reqwest` et expurgation des diagnostics
- **Décision** : Implémenter `NtfyNotifier` dans `src/adapters/ntfy.rs` en réutilisant `reqwest` (déjà présent dans `Cargo.toml`, zéro nouvelle dépendance) avec redirections désactivées (`Policy::none()`) et délai configuré (`timeout_ms`).
- **Justification** :
  - Désactiver les redirections empêche la fuite de l’en-tête `Authorization: Bearer` vers un autre hôte.
  - `Title` est encodé en UTF-8 valide sans caractères de contrôle via `HeaderValue::from_bytes` (accepté par `http` 1.x / `reqwest` 0.12 et par `ntfy`).
  - `Click` est défini avec l’URL pertinente validée (`pull_url` pour `pr_published`/`review_ready`, `run_url` sinon `pull_url` pour `ci_failed`, `issue_url` sinon `pull_url` pour `attempt_failed`, absent pour `quota_wait`).
  - Les erreurs réseau utilisent `error.is_timeout()` puis `error.without_url()` **et** passent par un `SecretRedactor` dédié contenant l’URL complète du topic, l’URL sans requête/fragment, les identifiants éventuellement intégrés dans l’URL et le jeton Bearer. Les réponses HTTP non-2xx ne journalisent que le code de statut (`ntfy HTTP status <code>`), jamais le corps de réponse ni l’URL.
- **Alternatives écartées** :
  - Appeler le binaire externe `curl` ou `ntfy` CLI : contraire au ticket (zéro outil externe sur VPS / Nix) et fragile sur l’expurgation des erreurs.

### 5. Exclusion des variables d’environnement et stratégie de tests sans socket
- **Décision** :
  - Exposer `Settings::notification_secret_envs(&self) -> Vec<String>` et `with_removed_env` / `with_removed_envs` sur `Workspaces`, `Codex`, `Antigravity`, `Grok` et `Claude`. En complément du filtrage par liste blanche des 4 agents, exclure explicitement tout nom déclaré dans `removed_env` garantit qu’aucune variable de notification (même homonyme d’une variable autorisée) ne peut atteindre un sous-processus.
  - Ajouter également l’URL et le jeton résolus au `SecretRedactor` global (`WorkflowAgents` et `Publisher::with_log_secrets`).
  - Structurer les tests en deux couches :
    1. Tests locaux **sans socket** (`tests/ntfy_contract.rs`, `tests/workflow.rs`, `tests/orchestration.rs`, `tests/workspace.rs`, `tests/codex_contract.rs`, `tests/antigravity_contract.rs`, `tests/grok_contract.rs`, `tests/claude_contract.rs`, tests unitaires `src/main.rs`) exécutés localement et en CI.
    2. Tests HTTP de bout en bout sur socket local (`tests/ntfy_http_contract.rs`) compilés localement (`--no-run`) et exécutés par le job `test` de `.github/workflows/nix.yml` aux côtés de `github_contract`.
