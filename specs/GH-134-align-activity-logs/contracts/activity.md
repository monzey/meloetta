# Contrat: chronologie d’activité

Surface d’observation seulement. Les champs HTTP existants ne changent pas de forme : `activity[]` (`kind`, `summary`, `status`, `at`), `current_activity`, `last_turn_summary`.

## Projection

Entrée : suite d’`ActivityStep` déjà assainies.
Sortie : chronologie d’au plus 50 étapes, selon [data-model.md](../data-model.md).

`fold_activity` applique exactement les mêmes règles que `Issue::push_activity`, afin que les contrats d’adaptateurs puissent vérifier la chronologie sans serveur HTTP.

## Grok (`stream-json`)

| Frame | Effet chronologie | Compte rendu |
| --- | --- | --- |
| `thinking` / `delta` avec `text` | Met à jour une réflexion `running` au texte accumulé | — |
| `thinking` / `completed` avec tampon non vide | Même ligne, statut `completed` | — |
| `thinking` / `completed` sans tampon | Aucune ligne | — |
| `assistant` avec texte non vide | Un `message` / `completed` | — |
| `result` après un message d’assistant | Pas de second `message`. Erreur explicite : `lifecycle` / `failed` | Dernier message d’assistant |
| `result` sans message d’assistant et avec `result` non vide | `message` au statut du tour | Texte `result` |

## Claude (`stream-json`)

| Bloc | Effet |
| --- | --- |
| `assistant` / `text` | `message` / `completed` |
| `assistant` / `thinking` ou `redacted_thinking` | `thinking` / `running`, libellé « Réflexion » |
| Outil puis résultat du même outil, sans étape entre les deux | Une ligne, statut final |
| `result` dont le texte assaini égale le dernier bloc `text` | Compte rendu seul, pas de second message |
| `result` au texte différent | `message` / `completed` et compte rendu |

## Antigravity (`stream-json`)

| Événement | Effet |
| --- | --- |
| `agent_response` / `DONE` | Un `message` / `completed` et le compte rendu, comme aujourd’hui |
| `result` au même texte que ce message | Compte rendu conservé, pas de second message |
| `result` au texte différent | Message et compte rendu du résultat |
| Outil ou fichier au libellé stable, `ACTIVE` puis `DONE` consécutifs | Une ligne au statut final |

## Codex

| Événement | Effet |
| --- | --- |
| `item/started` puis `item/completed` au même libellé | Une ligne au statut final (`completed` ou `failed`) |
| Libellés différents | Deux lignes |
| `reasoning` ou `thinking` qui prolonge une réflexion `running` | Une ligne |
| Deux réflexions au texte différent | Deux lignes |
