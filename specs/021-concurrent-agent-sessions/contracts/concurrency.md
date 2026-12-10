# Contrat de concurrence — GH-9

Dans le YAML de `WORKFLOW.md`, `agent.max_concurrent_agents` vaut 10 par défaut.
`agent.max_concurrent_agents_by_state` est une table optionnelle. Par exemple, avec un
plafond global de 3 et `{open: 2}`, deux tickets ouverts peuvent avoir une tentative
simultanée. Les états sans entrée valide utilisent le plafond global. Les clés sont
normalisées par suppression des espaces périphériques et passage en minuscules. Les entrées
non valides sont ignorées. La valeur positive la plus faible départage les clés équivalentes.
Les deux plafonds conditionnent chaque admission, y compris une relance.

`GET /api/v1/state` expose toutes les tentatives actives dans `running[]`, avec leur nombre
dans `counts.running`. La réponse par ticket expose au plus une tentative active. Les
totaux de durée par agent et globaux incluent la durée écoulée de chaque tentative active et
la durée de chaque tentative terminée. Une relance reportée pour saturation indique
`slot_unavailable` dans le champ `reason`.
