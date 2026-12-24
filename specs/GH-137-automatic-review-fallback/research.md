# Choix GH-137

## Préférence propre à la revue

- **Décision** : `automatic.fallback` est une liste ordonnée distincte de `agent.fallback`. `preference()` renvoie `agent` puis cette liste. Pendant `reviewing`, `dispatch` parcourt cette préférence et non `agent.preference()`.
- **Raison** : le ticket demande l’ordre déclaré dans la revue. L’ordre global des agents peut être différent, et un agent configuré mais absent de la revue ne doit pas relire.
- **Alternatives** : réutiliser tel quel `agent.fallback` dès que le relecteur est suspendu (écarté : le ticket exige une liste sous `review.automatic`) ; filtrer `agent.preference()` en gardant seulement les agents aussi présents dans la revue (écarté : l’ordre serait celui du workflow, pas celui de la revue).

## Agents admissibles

- **Décision** : rejeter `Unknown`, tout doublon avec `automatic.agent` ou dans la liste, et tout agent absent de `agent.kind` et `agent.fallback`. Une liste absente vaut une liste vide.
- **Raison** : ce sont les règles déjà appliquées à `agent.fallback`, plus l’appartenance aux agents configurés demandée par le ticket. Le champ reste facultatif.
- **Alternatives** : accepter un agent nommé seulement dans la revue (écarté : il ne serait pas un agent lancé par le workflow) ; exiger au chargement la capacité de publication (écarté : cette capacité est connue au runtime par l’adaptateur, comme pour la sélection actuelle).

## Quota, publication et borne

- **Décision** : conserver l’ordre actuel des filtres. Ignorer un agent sans `supports_publication`. Suspendre ceux dont le quota n’est pas échu. Lancer le premier restant et renseigner `Resume` (`from` = premier suspendu rencontré, `reason` = `agent_quota_exhausted`) comme aujourd’hui. Si aucun ne reste, planifier `agent_quota_wait` sur l’échéance la plus proche des agents de cette préférence qui ont été considérés pour le quota. Ne pas incrémenter `ReviewCycle.rounds` sur `QuotaExhausted`.
- **Raison** : `Outcome::QuotaExhausted` ne consomme déjà pas `max_rounds` et ne marque pas la revue bloquée. La bascule ne doit pas ajouter de consommation. L’échéance doit suivre les agents de la politique, pas un agent seulement présent dans `agent.fallback`.
- **Alternatives** : attendre toujours le reset de `automatic.agent` (écarté : c’est le défaut actuel) ; compter le quota comme un tour (écarté : une borne de 1 bloquerait la pull request sans verdict).
