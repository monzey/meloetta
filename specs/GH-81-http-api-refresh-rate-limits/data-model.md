# Modèle de données — GH-81

## 1. Commandes opérateur (`src/dashboard.rs` ↔ `src/orchestrator.rs`)

### `OperatorCommand`
Enum transmis sur le canal borné `mpsc::Sender<OperatorCommand>` (capacité 64) :

- `Retry { identifier: String, clear_local_handoff: bool, reply: oneshot::Sender<RetryCommandResult> }` *(existant)*
- `Refresh(RefreshGuard)` *(nouveau)* : demande un cycle immédiat `reload_workflow` + `poll` (`reconcile` + `poll`).

### `RefreshGuard`
Garde RAII léger détenant `pending: Arc<AtomicBool>` :

- Créé uniquement lorsqu’une requête `POST /api/v1/refresh` fait passer `pending` de `false` à `true` (`coalesced = false`).
- `Drop` exécute `self.pending.store(false, Ordering::Release)` de façon inconditionnelle (fin du cycle `poll`, arrêt de l’orchestrateur, ou échec d’envoi dans le canal).

### Corps de requête de `POST /api/v1/refresh`
Validation explicite sans structure vide `serde` (qui accepterait `[]`) :

- Corps vide / espaces blancs uniquement, ou `Value::Object(map)` avec `map.is_empty()` (<= 1 024 octets).
- Tout autre contenu (`[]`, `null`, scalaires, champs inconnus, JSON malformé, > 1 024 octets) est rejeté avec `400 Bad Request`.

## 2. Projection du tableau de bord (`src/dashboard.rs`)

### `Active` (aplati dans `ActiveRow`)
Champs existants conservés à l’identique : `agent_kind`, `resumed_from`, `resume_reason`, `quota_retry_at`, `attempt`, `turn_count`, `started_at`, `tokens`, `phase` (+ `seconds_running` sur `ActiveRow` et champs aplatis de `Issue`).

Champs ajoutés :
- `state: String` — état courant du ticket dans le tracker (`run.ticket.state.trim().to_owned()`), mis à jour lors de chaque réconciliation (`refresh_running`).
- `session_id: Option<String>` — identifiant de la session active (`run.session.clone()`), sérialisé en `null` avant `SessionEvent::Started` puis en chaîne non vide.

### `Projection`
Champs existants conservés : `issues`, `running`, `retrying`, `retryable`, `metrics_by_agent`.

Champ ajouté :
- `rate_limits: Option<serde_json::Map<String, serde_json::Value>>` — dernier instantané de limites de débit assaini (`None` tant qu’aucune donnée non secrète n’a été observée).

### Règles d’assainissement de `rate_limits`
- Clés supprimées récursivement (comparaison insensible à la casse, `-` normalisé en `_`) :
  - Correspondance exacte : `raw`, `header`, `headers`, `request_headers`, `response_headers`, `raw_headers`, `authorization`, `proxy_authorization`, `cookie`, `set_cookie`, `bearer`, `pat`.
  - Sous-chaîne sensible : `secret`, `password`, `passwd`, `credential`, `cookie`, `private_key`, `signing_key`, `api_key`, `apikey`, `auth`.
  - Clé contenant `token` associée à une valeur `String` (préserve les compteurs numériques comme `remaining_tokens` ou les sous-objets numériques comme `tokens: { remaining, limit }`).
- Valeurs `String` conservées : caviardées via `redact_secrets` (et nettoyage d’userinfo/query pour les URL `http`/`https`).
- Sous-objets non vides vidés intégralement par le filtrage : supprimés ; si l’objet racine non vide devient vide après filtrage, résultat `None` (`null`).

## 3. Transitions d’état notables

1. **Cycle de rafraîchissement coalescé** :
   - `Idle` (`refresh_pending = false`) —[`POST /api/v1/refresh`]→ `Pending/Running` (`refresh_pending = true`, réponse `202` avec `coalesced: false`, envoi `OperatorCommand::Refresh(guard)`).
   - `Pending/Running` (`refresh_pending = true`) —[`POST /api/v1/refresh`]→ `Pending/Running` (réponse `202` immédiate avec `coalesced: true`, aucune commande supplémentaire).
   - `Pending/Running` —[fin de `poll()` ou arrêt / fermeture canal (`drop(guard)`)]→ `Idle` (`refresh_pending = false`).
2. **Progression d’une tentative active (`running`)** :
   - Lancement (`start`) : `session_id: null`, `state: "<état initial>"`.
   - Démarrage session (`SessionEvent::Started`) : `session_id: "<id>"`.
   - Réconciliation (`refresh_running`) : `state: "<nouvel état tracker>"`.
3. **Progression de `rate_limits`** :
   - Démarrage : `rate_limits: null`.
   - `SessionEvent::Metrics { rate_limits: Some(obj) }` : `rate_limits` mis à jour avec `sanitize_rate_limits(&obj)`.
   - `SessionEvent::Metrics { rate_limits: None }` : dernier `rate_limits` conservé tel quel.
