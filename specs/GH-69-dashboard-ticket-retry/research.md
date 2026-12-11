# Recherche technique : Relance ciblée d’un ticket (GH-69)

## 1. Autorité unique de mutation et canal de commande

- **Decision**: Introduire un canal `tokio::sync::mpsc::channel::<OperatorCommand>(64)` détenu par `Orchestrator`, dont l’émetteur optionnel est cloné dans `DashboardState`. La route `POST /api/v1/{issue_identifier}/retry` envoie une commande avec un `oneshot::Sender<RetryCommandResult>` et attend la réponse ; la boucle principale de `Orchestrator::run` traite la commande dans son `tokio::select!`.
- **Rationale**: Préserve l’invariant Symphony §7.4 (une seule autorité sérialise toutes les mutations d’état) sans ajouter de `Mutex` partagé ni bloquer le flux SSE (qui lit uniquement le `watch::Receiver<Arc<Projection>>`). La réponse `202 Accepted` revient immédiatement après la mutation en mémoire, tandis que la réconciliation tracker et le lancement ont lieu au cycle suivant via la file `pending` à échéance `Instant::now()`.
- **Alternatives considered**:
  - `Arc<Mutex<OrchestratorState>>` partagé avec Axum : rejeté car multiplie les risques d’interblocage et contourne la boucle événementielle unique.
  - Lancer `tracker.refresh()` directement dans le handler HTTP : rejeté car couplerait la latence réseau GitHub au handler et briserait la sérialisation d’état.

## 2. Protection same-origin et anti-DNS-rebinding sur `POST /api/v1/{issue_identifier}/retry`

- **Decision**: Valider sur chaque `POST /api/v1/{issue_identifier}/retry` :
  1. `Host` (si présent) : doit désigner `127.0.0.1` ou `localhost` (avec port optionnel), bloquant le DNS rebinding.
  2. `Sec-Fetch-Site` (si présent) : doit valoir `same-origin` ou `none` (toute valeur `cross-site`, `same-site`, etc. retourne `403 Forbidden`).
  3. `Origin` (si présent) : doit être une origine `http://` sans chemin/requête/fragment/userinfo pointant sur `127.0.0.1` ou `localhost` et dont l’autorité `(host, effective_port)` correspond à `Host` s’il est présent (`Origin: null` est rejeté).
  4. `Referer` (si `Origin` est absent et `Referer` présent) : doit être une URL `http://` pointant sur `127.0.0.1` ou `localhost` et correspondant à `Host` s’il est présent.
  5. Aucun en-tête CORS `Access-Control-Allow-Origin` n’est émis ; toute méthode autre que `POST` renvoie `405 Method Not Allowed`.
- **Rationale**: Bloque intégralement les attaques CSRF navigateur (`<form>`, `fetch`, `sendBeacon`, iframes sandboxées) et le DNS rebinding, tout en permettant aux appels locaux depuis le tableau de bord same-origin et aux scripts opérateur locaux (`curl -X POST http://127.0.0.1:<port>/api/v1/GH-69/retry`) de fonctionner sans friction.
- **Alternatives considered**:
  - Exiger un en-tête personnalisé obligatoire (ex. `X-Requested-By`) : rejeté car casserait l’usage direct simple de `curl -X POST http://127.0.0.1:.../api/v1/{id}/retry` décrit dans le ticket.
  - Jeton CSRF stocké en cookie/HTML : inutilement complexe pour un serveur loopback mono-opérateur sans session multi-utilisateur alors que `Origin` + `Sec-Fetch-Site` + `Referer` + `Host` couvrent l’ensemble des vecteurs navigateur.

## 3. Distinction entre échec définitif bloqué, publication réussie et remise locale

- **Decision**:
  - Séparer `handed_off: HashSet<String>` (tickets publiés avec succès via `Outcome::HandedOff` sans revue) de `blocked: HashMap<String, BlockedTicket>` (tickets en échec définitif : `Outcome::Permanent`, `prompt_render_failed`, `publication_agent_unavailable`, `workspace_handoff_failed`, `review_pull_blocked`).
  - Suivre les tickets en remise locale dans `local_handoffs: HashMap<String, LocalHandoffTicket>` (alimenté à `Outcome::LocalHandoff` et lors de la découverte d’un marqueur valide dans `can_start()`, retiré au démarrage ou nettoyage).
  - Permettre aussi la relance immédiate d’un ticket dans `cleanup_pending` (qui a enregistré `failed` / `workspace_cleanup_failed`) en conservant le `Ticket` associé.
  - Propager l’ensemble autoritatif des IDs relançables dans `Projection` afin que `GET /api/v1/{issue_identifier}` expose `retryable: bool`.
- **Rationale**: Conforme à SPEC §13.7 (« the client-side app SHOULD consume this API rather than duplicating state logic ») et garantit une cohérence exacte entre la visibilité du bouton **Relancer** et la réponse de `POST /retry`, y compris après un retrait `retry_withdrawn` où `last_result` historique reste `failed`.
- **Alternatives considered**:
  - Déduire `retryable` uniquement dans le frontend à partir de `last_result.event` : rejeté car un ticket retiré après échec ou un ticket dont le blocage est levé deviendrait incohérent entre l’UI et l’API.

## 4. Rechargement à chaud du workflow et respect des règles d’ordonnancement

- **Decision**: Lorsqu’une commande opérateur accepte une relance, appeler `reload_workflow()` dans la boucle principale afin de lever un éventuel `dispatch_allowed = false` si l’opérateur vient de corriger `WORKFLOW.md`, puis laisser la branche `wait_until(due)` exécuter `retry_due()` au cycle suivant.
- **Rationale**: Garantit que toute relance passe exactement par le même chemin de validation que le reste de l’orchestrateur : `reconcile_retry()` (état actif/terminal, labels, `blocked_by` via `dispatchable`), `has_slot()` (`max_concurrent_agents` et `max_concurrent_agents_by_state`), `dispatch()` (quotas d’agents `self.quota` et `can_start()`).
- **Alternatives considered**:
  - Déclencher `start()` directement depuis `handle_operator_command` : rejeté car contournerait la vérification tracker, les dépendances `blocked_by`, les quotas et la concurrence.

## 5. Retrait sûr de `.git/meloetta-local-handoff`

- **Decision**: Ajouter `Workspaces::clear_local_handoff(&self, ticket: &Ticket) -> io::Result<bool>` qui vérifie l’absence de lien symbolique sur le répertoire de travail, sur `.git/meloetta-owner` et sur `.git/meloetta-local-handoff`, vérifie que le propriétaire correspond à `ticket.id`, vérifie que le marqueur est un fichier régulier (ou déjà absent -> `Ok(false)`), puis supprime le fichier.
- **Rationale**: Respecte SPEC §15.2 (sûreté filesystem) et empêche toute suppression arbitraire via lien symbolique ou copie appartenant à un autre ticket.
- **Alternatives considered**:
  - `fs::remove_file` direct sans vérification : rejeté car vulnérable aux liens symboliques et aux erreurs de propriété.
