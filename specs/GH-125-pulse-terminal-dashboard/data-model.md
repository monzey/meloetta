# Modèle — Pulse Terminal

## Catalogue d’instance

Produit uniquement par le routeur multi-workflows.

| Champ | Contrainte |
| --- | --- |
| `version` | version embarquée de Meloetta, chaîne non vide |
| `draining` | vrai si au moins une projection est en drain |
| `slots.used` | somme des tentatives actives, entier ≥ 0 |
| `slots.configured` | limite d’instance, entier ≥ 0 |
| `workflows` | tableau ordonné par rang, un élément par workflow chargé |

## Fiche workflow

| Champ | Contrainte |
| --- | --- |
| `rank` | entier de 1 à N, unique |
| `prefix` | `/workflows/<rank>/` |
| `tracker` | dépôt ou portée du suivi, sans jeton |
| `workflow_path` | chemin du fichier de workflow |
| `agents` | `kind` puis `fallback`, valeurs `codex`, `antigravity`, `claude`, `grok` |
| `counts.running` | tentatives actives |
| `counts.retrying` | relances planifiées |
| `counts.ready` | résultats `review_ready` |
| `counts.failed` | résultats `failed` uniquement |
| `slots.used` | égal à `counts.running` |
| `slots.configured` | `max_concurrent_agents` du workflow |
| `tokens` | mêmes champs que `agent_totals` (`input_tokens`, `output_tokens`, `total_tokens`, `seconds_running`) |
| `activity` | chaîne ou `null` ; activité courante assainie, sinon relance |
| `draining` | booléen de la projection |

## Instantané de workflow (champs ajoutés)

Les champs existants restent. Ajouts optionnels pour les clients actuels :

| Champ | Contrainte |
| --- | --- |
| `version` | version embarquée |
| `slots.used` | tentatives actives |
| `slots.configured` | `max_concurrent_agents`, 0 si le contexte n’a pas été noté |
| `workflow` | `null` si inconnu, sinon `tracker`, `path`, `agents` |

## Filtre des résultats

| Valeur | Règle |
| --- | --- |
| `all` | tous les tickets conservés, défaut |
| `ready` | `last_result.event == review_ready` |
| `failed` | `last_result.event` parmi `failed` et `retryable_failure` |

Le filtre est un état d’interface. Il n’est pas réinitialisé quand l’instantané est remplacé.

## Codage visuel

| Sujet | Ton |
| --- | --- |
| Identifiant `GH-xxx` | accent `#fb923c` |
| `antigravity` | good `#4ade80` |
| `codex` | info `#38bdf8` |
| `claude` | warning `#facc15` |
| `grok` | accent-alt `#e879f9` |
| En cours, SSE vivant, PR prête, CI OK | info ou good selon le libellé |
| Relance, CI en cours | warning |
| Remise en revue, copie remise | accent-alt |
| Échec | danger `#fda4af` |
