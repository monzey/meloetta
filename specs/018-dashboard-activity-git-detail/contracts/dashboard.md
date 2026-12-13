# Contrat — Fil d’activité en direct et détail Git du tableau de bord

Ce contrat étend le [contrat HTTP/SSE](../../011-live-dashboard/contracts/dashboard.md) et le [contrat Solid](../../016-solid-dashboard/contracts/dashboard.md) en préservant tous les champs v1 existants.

## Routes HTTP / SSE

| Méthode et route | Réponse |
| --- | --- |
| `GET /` | Document HTML Solid compilé |
| `GET /assets/{name}` | Ressources JavaScript et CSS embarquées |
| `GET /api/v1/state` | Instantané global JSON (`generated_at`, `draining`, `counts`, `running`, `retrying`, `issues`, `agent_totals`, `metrics_by_agent`, `codex_totals`, `rate_limits`) |
| `GET /api/v1/events` | Flux SSE `event: state` portant le même format JSON que `GET /api/v1/state` |
| `POST /api/v1/refresh` | Déclenche un cycle immédiat `poll` + `reconcile` (same-origin `127.0.0.1`, corps vide ou `{}`, `202 Accepted` avec coalescing, `405` sur autre méthode) |
| `POST /api/v1/drain` | Demande un arrêt progressif et renvoie `202 Accepted` avec le nombre de tentatives restantes |
| `GET /api/v1/{issue_identifier}` | Détail JSON du ticket avec `activity`, `last_turn_summary`, `git`, `running` et `retry` (ou 404 JSON si inconnu) |
| `POST /api/v1/{issue_identifier}/retry` | Relance ciblée d’un ticket bloqué, en relance planifiée ou en remise locale (voir [contrat de relance](../../GH-69-dashboard-ticket-retry/contracts/retry-api.md)) |

## Arrêt progressif

`POST /api/v1/drain` est disponible sur l’interface locale `127.0.0.1`. Il
utilise la même vérification d’origine que `POST /api/v1/refresh`. Une demande
cross-origin reçoit `403 Forbidden`. Les autres méthodes reçoivent
`405 Method Not Allowed` avec `Allow: POST`. Seuls un corps vide (espaces
autorisés) ou un objet JSON vide `{}` sont acceptés, dans la limite de
1024 octets. Tout autre corps reçoit `400 Bad Request`.

L’orchestrateur confirme le drain avec `202 Accepted` et une réponse JSON
telle que `{"draining":true,"active_attempts":2}`. `active_attempts` compte
toutes les tentatives encore en cours au moment de la confirmation et peut
valoir zéro. Répéter la demande renvoie le compte courant. Si l’orchestrateur
est indisponible avant la confirmation, la route répond `503 Service Unavailable`.

Les instantanés `GET /api/v1/state` et les événements SSE `state` ajoutent
le booléen `draining`, initialement `false`. Le drain suspend les nouveaux
lancements, les relances et les tours de continuation. Il conserve les
réconciliations et les contrôles d’inactivité. Quand les tentatives actives
sont terminées, le service sauvegarde son état et quitte avec le code 0.
Le signal Unix `SIGUSR1` offre la même commande sans serveur HTTP.

## Champs ajoutés aux projections de tickets

Chaque objet ticket présent dans `issues[]`, aplati dans `running[]` et `retrying[]`, ainsi que dans `GET /api/v1/{issue_identifier}`, expose :

- `issue_title` (`string`) : titre courant du ticket.
- `current_activity` (`object | null`) : dernière étape normalisée enregistrée :
  ```json
  {
    "kind": "command",
    "summary": "cargo test --locked",
    "status": "running",
    "at": "2026-12-10T21:00:00Z"
  }
  ```
  - `kind` ∈ `{"command", "file", "tool", "message", "thinking", "lifecycle"}`
  - `summary` : résumé court sanitizé (<= 200 caractères)
  - `status` ∈ `{"running", "completed", "failed", null}`
  - `at` : date UTC RFC 3339

En conformité avec `SPEC.md` §13.3 et §13.7.2 (voir [contrat HTTP v1 GH-81](../../GH-81-http-api-refresh-rate-limits/contracts/http-api.md)) :

- `GET /api/v1/state` (et les événements SSE `state`) exposent `"rate_limits"` (`object | null`), valant `null` avant toute observation non secrète, ou le dernier instantané JSON de limites de débit assaini de tout jeton, en-tête sensible ou champ brut (`SPEC.md` §15.3).
- Chaque entrée `running[]` de `GET /api/v1/state` et l’objet `running` de `GET /api/v1/{issue_identifier}` exposent `"session_id"` (`string | null`, `null` avant démarrage de session) et `"state"` (`string`, état courant du ticket dans le tracker).

## Réponse `GET /api/v1/{issue_identifier}`

En plus des champs du ticket (`issue_id`, `issue_identifier`, `issue_title`, `issue_url`, `last_event`, `last_result`, `review`, `current_activity`) et des champs `running` / `retry` existants, la réponse expose :

- `activity` (`array<ActivityStep>`) : jusqu’aux 50 dernières étapes normalisées du ticket, classées de la plus ancienne à la plus récente.
- `last_turn_summary` (`string | null`) : dernier compte rendu assaini (<= 2 000 caractères), ou `null`. Antigravity peut l’actualiser pendant une réponse, à la clôture du message et à la réception du résultat final.
- `git` (`object | null`) : aperçu lecture seule de la copie de travail calculé à la demande, ou `null` si la copie n’existe pas encore, est en cours de préparation, a été nettoyée ou ne peut pas être vérifiée :
  ```json
  {
    "branch": "meloetta/GH-40",
    "head_sha": "0123456789abcdef0123456789abcdef01234567",
    "head_short_sha": "0123456",
    "base_ref": "origin/main",
    "commits_ahead": [
      { "sha": "0123456", "subject": "feat(dashboard): expose live activity feed" }
    ],
    "commits_ahead_total": 1,
    "files": [
      { "path": "src/dashboard.rs", "status": "modified", "additions": 42, "deletions": 8 }
    ],
    "files_total": 1,
    "dirty": true
  }
  ```

Un ticket inconnu renvoie toujours `404 Not Found` avec `{"error":{"code":"issue_not_found","message":"Issue not found"}}`.

Quand GitHub confirme un conflit pour la publication suivie, `last_result.event`
et le motif de relance valent `pr_merge_conflict`. Le fil d’activité et
l’interface affichent « Conflit de fusion avec la branche de base ». Ce motif
couvre l’attente d’un nouvel essai de synchronisation ou le délai précédant la
reprise de l’agent. Un calcul de fusion encore indéterminé conserve `ci_waiting`.

## Garanties de sécurité et confidentialité

- Aucun payload brut d’intégration, variable d’environnement, jeton, identifiant secret, chemin de socket interne ou sortie brute de commande n’est exposé sur `/api/v1/state`, `/api/v1/events` ou `/api/v1/{issue_identifier}`.
- Les chemins de `git.files` sont strictement relatifs à la copie de travail.
- L’inspection Git n’exécute aucun hook (`core.hooksPath=/dev/null`), ne prend aucun verrou optionnel (`GIT_OPTIONAL_LOCKS=0`), utilise un environnement vide hors `PATH` et est bornée par un délai court (3 s).

## Comportement de l’interface tableau de bord

- Toutes les cartes (tentatives actives, relances, derniers résultats) affichent `issue_title` aux côtés de `issue_identifier`.
- Les cartes actives affichent en direct `current_activity` (libellé français de `kind` · `summary`, statut éventuel et horodatage).
- Chaque carte propose un déclencheur accessible au clavier ouvrant la vue détail du ticket (`GET /api/v1/{issue_identifier}`).
- Tant que la vue détail est ouverte, chaque événement SSE `state` déclenche un rafraîchissement non bloquant du détail du ticket sélectionné. La vue détail se ferme via son bouton ou la touche `Escape`.
