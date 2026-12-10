# Contrat — Projection du flux Antigravity

| Entrée headless | Projection opérateur |
| --- | --- |
| `agent_response`, `ACTIVE` | Aperçu assaini dans `last_turn_summary` au fil des mots complets. |
| `agent_response`, `DONE` | Un Message terminé et un compte rendu, avec ou sans fragments précédents. |
| `result.response` | Message terminal et compte rendu final. Si absent, les champs historiques restent des replis. |
| `tool_info` / `tool_name` | Commande, Fichier ou Outil. Le nom interne de `tool_info` précède le nom externe. Les paramètres utiles sont sélectionnés individuellement. |
| `subagent_info.subagents` | Outil résumant une délégation à partir de libellés de type ou de rôle. Les URIs, identifiants privés et sorties d’outils restent internes. |
| `user_input`, `checkpoint` | Aucune entrée dans la timeline. |
| `thinking`, `thought`, `reasoning` | Réflexion explicite si une de ces étapes est reçue. Le seul compteur `thinking_tokens` ne produit aucune entrée. |

Voir les [champs du tableau de bord](../../018-dashboard-activity-git-detail/contracts/dashboard.md)
pour les formats et limites observables. Le compte rendu peut évoluer avant le
résultat final. Les formats d’activité historiques restent acceptés.
