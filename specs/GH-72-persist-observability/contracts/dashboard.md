# Contrat — Tableau de bord après redémarrage

`GET /api/v1/state` conserve sa forme. Les champs `metrics_by_agent` et
`agent_totals` intègrent les cumuls restaurés. La liste `issues` inclut les
résultats restaurés, avec au plus une ligne par ticket. Les détails d’un ticket
restauré sont accessibles par `GET /api/v1/{identifier}`. Les actions et les
tentatives actives dépendent de l’état courant de l’orchestrateur et du tracker.
