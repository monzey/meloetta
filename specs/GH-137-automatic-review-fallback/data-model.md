# Modèle GH-137

## Politique de revue automatique

Entité existante `AutomaticReviewSettings`.

| Champ | Contrainte |
| --- | --- |
| `agent` | Inchangé. Agent configuré, différent de `Unknown`. |
| `fallback` | `Vec<AgentKind>`. Absent au chargement : liste vide. Chaque élément est un agent configuré (`agent.kind` ou `agent.fallback`), différent de `Unknown`, différent de `agent` et des éléments précédents de `fallback`. |
| `instructions` | Inchangé. Texte non vide. |
| `max_rounds` | Inchangé. Entier strictement positif. Un quota ne l’incrémente pas. |

`preference()` produit `agent`, puis `fallback` dans l’ordre déclaré.

## Sélection pendant une revue

Pour un cycle dont l’étape est la revue :

1. Parcourir `preference()` dans l’ordre.
2. Ignorer un agent qui ne satisfait pas `supports_publication`.
3. Si son quota est encore dû, retenir son échéance si elle est la plus proche.
4. Sinon, lancer la revue sur cet agent. Si un agent précédent de la préférence était suspendu, enregistrer la reprise de quota depuis le premier de ces agents.
5. Si aucun agent n’a été lancé et qu’au moins une échéance a été retenue, attendre `agent_quota_wait` jusqu’à la plus proche.

Hors revue, `agent.preference()` reste la seule liste.

## Hors périmètre

Pas de nouveau motif, pas de nouveau champ de reprise, pas de changement de `ReviewCycle.rounds` sur un quota.
