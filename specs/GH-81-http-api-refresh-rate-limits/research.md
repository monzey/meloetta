# Recherche et décisions de conception — GH-81

## 1. Coalescing et réveil immédiat pour `POST /api/v1/refresh`

- **Decision**: Combiner un indicateur atomique `refresh_pending: Arc<AtomicBool>` détenu par `DashboardState` avec un garde RAII `RefreshGuard` encapsulé dans `OperatorCommand::Refresh(RefreshGuard)` sur le canal borné `mpsc::Sender<OperatorCommand>` existant.
- **Rationale**:
  - `POST /api/v1/refresh` doit renvoyer `202 Accepted` immédiatement sans attendre la fin des appels réseau du tracker (non bloquant pour les clients HTTP et le flux SSE).
  - Lorsqu’une première requête arrive, `refresh_pending.swap(true, Ordering::AcqRel)` retourne `false` (`coalesced: false`) et envoie un unique `OperatorCommand::Refresh(guard)` dans `self.commands`.
  - Toute requête concurrente ou ultérieure arrivant avant la fin du cycle (qu’elle arrive avant que l’orchestrateur ne dépile la commande ou pendant l’exécution de `self.poll()`) observe `true` (`coalesced: true`), vérifie `!commands.is_closed()`, renvoie immédiatement `202 Accepted` et n’ajoute aucune commande dupliquée dans le canal.
  - Dès que `self.poll(dispatch_allowed)` se termine (ou si le canal échoue à l’envoi / si l’orchestrateur s’arrête en cours de route), `Drop` sur `RefreshGuard` remet `refresh_pending` à `false` avec `Ordering::Release`, permettant au prochain `POST /api/v1/refresh` de déclencher un nouveau cycle (`coalesced: false`).
  - Dans `Orchestrator::run`, le traitement de `OperatorCommand::Refresh(_guard)` exécute `dispatch_allowed = self.reload_workflow()`, lance `self.poll(dispatch_allowed)` (qui effectue `stop_stalled`, `refresh_running`, puis `issues_by_states` et `dispatch`), puis réarme `ticks` à `Instant::now() + period` pour éviter un double sondage immédiat si le tick périodique était imminent.
- **Alternatives considered**:
  - *Réponse synchrone par `oneshot` depuis la boucle d’orchestration*: bloquerait le gestionnaire HTTP pendant toute la durée d’un `poll()` lent déjà en cours, nuisant à la latence de `202 Accepted`.
  - *`tokio::sync::Notify` séparé sans `OperatorCommand`*: ne permettrait pas de détecter proprement la fermeture du canal orchestrateur (`503 Service Unavailable`) ni de partager l’architecture `OperatorCommand` demandée par le ticket et testée directement dans `src/dashboard.rs`.

## 2. Priorité de route et réponse `405 Method Not Allowed` sur `/api/v1/refresh`

- **Decision**: Enregistrer la route statique `.route("/api/v1/refresh", post(refresh).fallback(refresh_method_not_allowed))` sur le routeur Axum en complément de `.route("/api/v1/{identifier}", get(issue))`.
- **Rationale**:
  - Dans le routeur `matchit` d’Axum, une route statique (`/api/v1/refresh`) a priorité sur un segment dynamique (`/api/v1/{identifier}`), garantissant que `GET /api/v1/refresh` ne tombe jamais sur `issue("refresh")` (`404`).
  - L’utilisation de `.fallback(refresh_method_not_allowed)` sur le `MethodRouter` permet de renvoyer `405 Method Not Allowed` avec l’en-tête standard `Allow: POST`, `Cache-Control: no-store` et une enveloppe JSON conforme à `SPEC.md` §13.7.2 (`{"error":{"code":"method_not_allowed","message":"Method not allowed"}}`).
- **Alternatives considered**:
  - *`post(refresh)` sans fallback personnalisé*: retourne bien `405` avec `allow: POST`, mais avec un corps vide au lieu de l’enveloppe JSON recommandée par `SPEC.md` §13.7.2.

## 3. Validation du corps de `POST /api/v1/refresh` et protection same-origin

- **Decision**: Réutiliser intégralement `verify_same_origin(&headers)` (introduit en GH-69), borner le corps à 1 024 octets (`MAX_OPERATOR_BODY_BYTES`), accepter un corps vide/espaces ou un objet JSON vide `{}` (`matches!(serde_json::from_slice::<Value>(&bytes), Ok(Value::Object(map)) if map.is_empty())`), et renvoyer `400 Bad Request` (`invalid_request`) pour tout autre corps (y compris `[]`, `null`, scalaires ou champs inconnus).
- **Rationale**:
  - Garantit une surface de sécurité homogène entre tous les endpoints mutatifs (`POST /api/v1/refresh` et `POST /api/v1/{identifier}/retry`).
  - Rejette proprement les JSON malformés, les types non-objet (`[]`, `null`, scalaires), les champs inconnus et les corps surdimensionnés dans l’enveloppe JSON standard.
- **Alternatives considered**:
  - *Ignorer le corps*: violerait l’exigence explicite de rejeter un JSON invalide avec `400 Bad Request`.

## 4. Assainissement récursif de `rate_limits` (`SPEC.md` §15.3)

- **Decision**: Exposer `"rate_limits"` dans `Projection::snapshot()` à partir de `self.metrics.rate_limits`, après passage par une fonction pure `sanitize_rate_limits(&Map<String, Value>) -> Option<Map<String, Value>>` dans `src/dashboard.rs` qui réutilise `crate::agent::redact_secrets`.
- **Rationale**:
  - Préserve intact le format des journaux `session_metrics` tout en garantissant qu’aucun jeton, identifiant secret, en-tête HTTP sensible ou champ brut (`raw`) ne fuite sur `/api/v1/state` ou `/api/v1/events`.
  - Évite le faux positif sur les compteurs numériques contenant le mot `token` (par exemple `remaining_tokens: 5000` ou `tokens: {"limit": 10000, "remaining": 5000}`) en ne supprimant une clé contenant `token` que lorsqu’elle porte une valeur chaîne (ex. `access_token`, `auth_token`, `token: "..."`), tandis que les clés intrinsèquement sensibles (`authorization`, `proxy-authorization`, `headers`, `header`, `cookie`, `set-cookie`, `secret`, `password`, `passwd`, `credential`, `api_key`, `apikey`, `private_key`, `signing_key`, `auth`, `bearer`, `pat`, `raw`) sont supprimées quel que soit leur type.
  - Les valeurs chaîne conservées passent par `redact_secrets` (et suppression de query/userinfo si URL `http(s)`) pour caviarder tout `Bearer ...`, `Basic ...`, `KEY=VALUE` sensible ou préfixe de jeton connu (`ghp_`, `github_pat_`, `sk-`, `xai-`, `AKIA`).
  - Si un objet non vide perd tous ses champs après assainissement (par exemple `{"raw": "fixture-secret"}`), `sanitize_rate_limits` renvoie `None` (`null` en JSON), préservant également la compatibilité avec le test de sûreté existant dans `tests/orchestration.rs`.
- **Alternatives considered**:
  - *Liste blanche stricte (`primary`, `secondary` uniquement)*: trop rigide vis-à-vis des futurs champs légitimes des différents agents (Codex, Antigravity, Grok) et de `SPEC.md` §13.3/§13.7.2 qui attend le dernier payload `rate_limits` générique.
  - *Exposition brute sans assainissement*: risquerait d’exposer des en-têtes ou jetons transmis par un adaptateur et casserait `SPEC.md` §15.3 ainsi que le test de sûreté existant.

## 5. Format de `session_id` et `state` sur les entrées `running`

- **Decision**: Ajouter `pub state: String` (`run.ticket.state.trim().to_owned()`) et `pub session_id: Option<String>` (`run.session.clone()`) à `dashboard::Active`, aplati dans `ActiveRow`.
- **Rationale**:
  - `ActiveRow` étant partagé entre `GET /api/v1/state` (`running[]`), `GET /api/v1/events` (`running[]`) et `GET /api/v1/{issue_identifier}` (`running`), les deux endpoints exposent automatiquement exactement les mêmes champs cohérents.
  - `run.ticket.state.trim()` conserve la casse d’origine du tracker (par exemple `"open"` pour GitHub, `"In Progress"` conforme à l’exemple de `SPEC.md` §13.7.2) tout en supprimant d’éventuels espaces superflus.
  - `run.session` vaut `None` (`null` en JSON) avant `SessionEvent::Started` puis contient l’identifiant exact déjà journalisé dans `session_started` / `session_metrics`.
  - Aucun nom de champ n’entre en collision avec `Issue` ni avec le code SolidJS existant (`dashboard/src/`).
- **Alternatives considered**:
  - *Mettre `state` uniquement sur `Issue`*: exposerait `state` partout (y compris `issues[]` et `retrying[]`) au lieu de cibler précisément `running` comme demandé, et risquerait de conserver un état périmé pour un ticket arrêté. L’ajout sur `Active` répond exactement au périmètre demandé et reflète l’état courant réconcilié de la tentative active.
