# Modèle de données : Relance ciblée d’un ticket (GH-69)

## 1. Structures internes (`src/orchestrator.rs`)

### `BlockedTicket`
Entrée stockée dans `Orchestrator::blocked: HashMap<String, BlockedTicket>` (clé : `issue_id`) pour tout ticket bloqué sur un échec définitif.
- `ticket: Ticket` — dernière représentation connue du ticket (incluant `id`, `identifier`, `native_ref` nécessaires au rafraîchissement tracker).
- `workspaces: Workspaces` — racine et configuration de copie associées.
- `attempt: u32` — numéro de tentative à utiliser lors d’une relance opérateur (`>= 1`).

### `LocalHandoffTicket`
Entrée stockée dans `Orchestrator::local_handoffs: HashMap<String, LocalHandoffTicket>` (clé : `issue_id`) pour un ticket en remise locale (`.git/meloetta-local-handoff`).
- `ticket: Ticket`
- `workspaces: Workspaces`
- `attempt: u32`

### `CleanupPending`
Entrée stockée dans `Orchestrator::cleanup_pending: HashMap<String, CleanupPending>` (clé : `issue_id`) remplaçant `HashMap<String, Workspaces>` afin de conserver `ticket: Ticket` et `workspaces: Workspaces` en cas d’échec de nettoyage (`workspace_cleanup_failed`).

### `OperatorCommand` (partagé `crate` entre `dashboard` et `orchestrator`)
- `OperatorCommand::Retry { identifier: String, clear_local_handoff: bool, reply: oneshot::Sender<RetryCommandResult> }`

### `RetryCommandResult`
- `Accepted { issue_id: String, issue_identifier: String, previous_state: &'static str, cleared_local_handoff: bool }`
- `NotFound`
- `AlreadyRunning`
- `NotRetryable`
- `Failed(String)`

## 2. Projection du tableau de bord (`src/dashboard.rs`)

### `Projection`
Ajoute :
- `retryable: HashSet<String>` — ensemble des `issue_id` actuellement relançables (`!running && (pending || blocked || local_handoffs || cleanup_pending)`).

### `IssueDetail` (`GET /api/v1/{issue_identifier}`)
Ajoute le champ :
- `retryable: bool` — `projection.retryable.contains(&issue.issue_id) && running.is_none()`.

## 3. Transitions d’état sur `OperatorCommand::Retry`

| État courant du ticket | Action orchestrateur | Nouvel état immédiat | Résultat commande |
| --- | --- | --- | --- |
| Dans `running` | Aucune mutation ; tentative active préservée | Inchangé (`running`) | `AlreadyRunning` (`409`) |
| Dans `pending` | Retire `.git/meloetta-local-handoff` si demandé et présent ; avance `due = Instant::now()`, `due_at = now` ; `recovery_dirty = true` ; log `operator_retry_requested` ; `dashboard.record` | `pending` (échéance immédiate) | `Accepted { previous_state: "retrying" }` (`202`) |
| Dans `blocked` | Retire `.git/meloetta-local-handoff` si demandé et présent ; retire de `blocked` ; log `operator_retry_requested` ; `dashboard.record` ; insère `Retry` dans `pending` avec `delay = 0`, `reason = "operator_retry_requested"` | `pending` (échéance immédiate) | `Accepted { previous_state: "blocked" }` (`202`) |
| Dans `local_handoffs` | Vérifie/retire `.git/meloetta-local-handoff` si demandé (erreur si refusé ou échec FS) ; retire de `local_handoffs` ; log `operator_retry_requested` ; `dashboard.record` ; insère `Retry` dans `pending` avec `delay = 0`, `reason = "operator_retry_requested"` | `pending` (échéance immédiate) | `Accepted { previous_state: "local_handoff" }` (`202`) |
| Dans `cleanup_pending` | Log `operator_retry_requested` ; `dashboard.record` ; insère `Retry` dans `pending` avec `delay = 0`, `reason = "operator_retry_requested"` | `pending` (échéance immédiate) | `Accepted { previous_state: "blocked" }` (`202`) |
| Connu dans `dashboard` ou `handed_off`, hors états ci-dessus (`review_ready`, `published`, `withdrawn`, etc.) | Aucune mutation | Inchangé | `NotRetryable` (`409`) |
| Absent de tout état connu | Aucune mutation | Inchangé | `NotFound` (`404`) |

## 4. État frontend de relance (`dashboard/src/App.jsx` & `TicketDetail.jsx`)

Objet `retryState`:
- `identifier: string | null`
- `status: 'idle' | 'submitting' | 'success' | 'error'`
- `message: string | null`

Règles de validation UI :
- Le bouton **Relancer** est affiché uniquement si `isRetryable(detail)` vaut `true`.
- Pendant `status === 'submitting'`, le bouton est désactivé (`disabled`, `aria-busy="true"`).
- Le retour visuel (`retry-feedback`) reste visible après la transition éventuelle du ticket vers `running` jusqu’à fermeture ou changement de ticket sélectionné.
