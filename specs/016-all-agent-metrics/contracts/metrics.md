# Contrat — Métriques de tous les agents

`GET /api/v1/state` et les événements SSE `state` de `GET /api/v1/events` exposent `agent_totals` pour le cumul global et `metrics_by_agent` pour la ventilation par identifiant d’agent en snake_case. Les valeurs contiennent `input_tokens`, `output_tokens`, `total_tokens` et `seconds_running`. Chaque agent apparaît dès sa première tentative. `codex_totals` reste la vue Codex existante.

Les lignes actives exposent `seconds_running` et `tokens`. Une valeur `tokens: null` signifie qu’aucun compteur n’est disponible. Sinon, chaque compteur absent vaut `null`. Les durées incluent les tentatives actives à l’instant de prise de l’état. Le tableau de bord prolonge ces durées côté client pendant la connexion SSE.

`session_metrics` est émis à réception d’une notification de métriques et à la fin de toute tentative. `agent_kind` identifie son agent. Les compteurs et la durée du journal sont globaux. Les champs de contexte et les dernières limites reçues suivent le [contrat des journaux](../../009-codex-session-metrics/contracts/session-metrics.md).
