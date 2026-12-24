# Data Model: Politique de revue du workflow

Aucune entité Rust nouvelle. Le modèle est celui déjà parsé dans `GitHubReviewSettings` et `AutomaticReviewSettings`.

## Revue du dépôt

| Champ | Valeur | Règle |
| --- | --- | --- |
| `status` | `In Review` | Conservé. État ni actif ni terminal du projet GitHub. |
| `workflow` | `nix.yml` | Conservé. Fichier de CI à extension `yml`. |
| `label` | absent | Interdit avec `github_project`. |

## Politique automatique

| Champ | Valeur | Règle |
| --- | --- | --- |
| `agent` | `codex` | Doit appartenir à `agent.kind` ou `agent.fallback`, et ne pas être inconnu. |
| `max_rounds` | `3` | Entier strictement positif. Inclut la première revue et les relances transitoires, selon `docs/github-publish.md`. |
| `instructions` | texte non vide | Voir le contrat. Pas de secret. |

## Prompt développeur

Les sections existent seulement si `review_status` ou `review_label` est rendu, ce qui est le cas de ce dépôt (`In Review`).

- **Attente**: après `github_publish`, une réponse `automatic_review_pending` termine la tentative.
- **Reprise**: les observations d’une revue automatique en demande de corrections sont traitées si elles s’appliquent encore, puis un nouveau commit est publié sur la même pull request.

## Transitions inchangées

Publication développeur → signal d’attente → suivi CI par Meloetta → session relecteur (copie intacte) → accord puis remise humaine, ou corrections puis nouvelle publication. Une pull request fermée, fusionnée ou hors périmètre bloque avant publication.
