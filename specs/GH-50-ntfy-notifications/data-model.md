# Modèle de données — Notifications ntfy (GH-50)

## 1. Configuration Workflow (`src/workflow.rs`)

### `NotificationKind`
Énumération sérialisée en `snake_case` :
- `PrPublished` (`"pr_published"`) — actif par défaut
- `ReviewReady` (`"review_ready"`) — actif par défaut
- `CiFailed` (`"ci_failed"`) — optionnel, inactif par défaut
- `AttemptFailed` (`"attempt_failed"`) — optionnel, inactif par défaut
- `QuotaWait` (`"quota_wait"`) — optionnel, inactif par défaut

### `NotificationsSettings`
Section top-level optionnelle (`notifications` dans `Settings`), `#[serde(default, deny_unknown_fields)]` :
- `ntfy: Option<NtfySettings>`

Méthodes :
- `secret_env_names(&self) -> Vec<String>` : liste dédupliquée des noms de variables `$VAR_NAME` déclarés par les fournisseurs configurés.

### `NtfySettings`
Sous-section `notifications.ntfy`, `#[serde(deny_unknown_fields)]` :
- `url: String` — obligatoire si `ntfy` est présent ; chaîne non vide sans caractères de contrôle ; soit référence `$VAR_NAME` valide (`[A-Za-z_][A-Za-z0-9_]*`), soit URL `http://` ou `https://` valide avec hôte et chemin de topic non vide.
- `token: Option<String>` — optionnel (`None` si omis ou `null`) ; si présent, chaîne non vide sans caractères de contrôle ; soit référence `$VAR_NAME` valide, soit valeur littérale sur une ligne.
- `events: Vec<NotificationKind>` — optionnel, défaut `[PrPublished, ReviewReady]` ; valeurs inconnues rejetées ; dédupliqué en préservant l’ordre.
- `timeout_ms: u64` — optionnel, défaut `10_000` ; strictement positif (`>= 1`).

### `ResolvedNtfySettings`
Configuration résolue prête pour l’adaptateur `ntfy` :
- `url: String` — URL HTTP(S) complète validée (jamais journalisée).
- `token: Option<String>` — jeton Bearer résolu (absent si non configuré ou si `$VAR` absent/vide ; rejeté s’il contient des caractères de contrôle).
- `events: Vec<NotificationKind>` — événements souscrits.
- `timeout: Duration` — durée issue de `timeout_ms`.

## 2. Interface interne d’orchestration (`src/orchestrator/notifications.rs`)

### `NotificationEvent`
Type d’événement normalisé, indépendant du fournisseur :
- `kind: NotificationKind`
- `issue_id: Option<String>` — renseigné pour `PrPublished`, `ReviewReady`, `CiFailed`, `AttemptFailed` ; `None` pour `QuotaWait`.
- `issue_identifier: Option<String>` — ex. `"GH-46"` ; `None` pour `QuotaWait`.
- `issue_title: Option<String>` — titre du ticket ; `None` pour `QuotaWait`.
- `issue_url: Option<String>` — URL GitHub de l’issue si disponible.
- `pull_url: Option<String>` — URL de la PR si disponible.
- `commit: Option<String>` — SHA complet du commit publié/vérifié si disponible.
- `run_url: Option<String>` — URL du run CI si disponible.
- `reason: Option<String>` — motif concis (ex. `"ci_failed"`, `"review_pull_blocked"`, `"max_failures_reached"`, `"antigravity_permission_denied"`).
- `due_at: Option<String>` — horodatage RFC 3339 de la prochaine échéance de quota (`QuotaWait`).

### `Notifier` (trait)
- `fn subscribes(&self, kind: NotificationKind) -> bool` (défaut `true`)
- `fn timeout(&self) -> Duration` (défaut `10_000 ms`)
- `fn notify(&self, event: NotificationEvent) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>>`

## 3. État de déduplication et de file bornée (`NotificationQueue`)

- `capacity: usize` — défaut `32` (total en attente + en vol).
- `permits: Arc<Semaphore>` — bornage exact sans attente (`try_acquire_owned`).
- `delivered_commits: HashSet<(NotificationKind, String, Option<String>)>` — déduplication indépendante par `(kind, issue_id, commit)` pour `PrPublished` et `ReviewReady`.
- `last_quota_due_at: Option<String>` — dernière échéance `due_at` notifiée pour `QuotaWait`.
- Réinitialisé lors d’un changement de périmètre tracker (`scope_changed`).

## 4. Transitions d’état émettant des notifications

| Transition orchestrateur | `NotificationKind` | Déduplication | Champs clés |
| --- | --- | --- | --- |
| `SessionEvent::TrackReview` (scope actif, non retiré) | `PrPublished` | `(PrPublished, issue_id, commit)` | `pull_url`, `commit`, `issue_url` |
| `SessionEvent::Finished` avec `Outcome::HandedOff` | `PrPublished` | `(PrPublished, issue_id, commit)` | `pull_url`, `commit` (depuis `review_target` / `last_publication`), `issue_url` |
| `SessionEvent::Finished` avec `Outcome::ReviewReady` | `ReviewReady` | `(ReviewReady, issue_id, commit)` | `pull_url`, `commit`, `issue_url` |
| `follow_review` avec `ReviewOutcome::Ready` | `ReviewReady` | `(ReviewReady, issue_id, commit)` | `pull_url`, `commit`, `issue_url` |
| `follow_review` avec `ReviewOutcome::Failed` | `CiFailed` | aucune (chaque échec CI suivi) | `pull_url`, `commit`, `run_url`, `reason = "ci_failed"` |
| Échec définitif (`Outcome::Permanent` hors arrêt, `review_pull_blocked`, `max_failures_reached`, `prompt_render_failed`, `publication_agent_unavailable`, `workspace_handoff_failed`) | `AttemptFailed` | aucune (transition unique vers `blocked`) | `reason`, `issue_url`, `pull_url` (si connu), `commit` (si connu), `run_url` (si connu) |
| `dispatch` met en attente `agent_quota_wait` alors que tous les agents configurés sont suspendus | `QuotaWait` | `due_at` (prochaine échéance minimale) | `due_at` |
