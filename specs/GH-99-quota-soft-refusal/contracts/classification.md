# Contrat — Classement d’un tour Antigravity

Un tour est la réunion du diagnostic, du résultat et des erreurs d’outil.

| Signaux du même tour | Issue |
| --- | --- |
| Quota explicite, avec « Resets in … », et refus headless (`PERMISSION_DENIED` ou soft-refus) | Quota épuisé, échéance conservée |
| Quota explicite sans échéance exploitable, et refus headless | Quota épuisé, sans date |
| Erreur structurée de quota et refus headless | Quota épuisé |
| Refus headless seul, y compris « soft-denying » | `antigravity_permission_denied` |
| Authentification, avec ou sans quota | `antigravity_authentication_required` |
| Erreur d’outil ordinaire | `antigravity_tool_failed` |

Quand l’issue est un quota et qu’un agent suivant est disponible, l’orchestrateur suspend l’agent courant, reprend la même copie sans délai de relance ordinaire, et les vues portent `agent_quota_exhausted`, l’agent suspendu et l’échéance. Un refus seul ne bascule pas et reste un échec définitif.
