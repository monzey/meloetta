# Modèle de données: Journaux d’activité alignés

Aucun champ JSON nouveau. Les entités existantes changent de règles de mise à jour.

## Étape d’activité (`ActivityStep`)

| Champ | Contrainte |
| --- | --- |
| `kind` | `command`, `file`, `tool`, `message`, `thinking`, `lifecycle` |
| `summary` | Texte assaini, au plus 200 caractères Unicode, ellipse comprise |
| `status` | Absent, `running`, `completed` ou `failed` |
| `at` | Horodatage RFC 3339 de la dernière mise à jour de la ligne |

Relations : au plus 50 étapes par ticket, de la plus ancienne à la plus récente. `current_activity` pointe vers la dernière étape reçue, y compris après une mise à jour sur place.

### Transitions sur la dernière étape

| Dernière étape | Étape reçue | Effet |
| --- | --- | --- |
| Même `kind`, même `summary`, même `status` | — | `at` actualisé |
| Même `kind`, même `summary`, statut absent ou `running` | `completed` ou `failed` | `status` et `at` actualisés |
| `thinking` / `running` | `thinking` dont le libellé prolonge le précédent | `summary`, `status` et `at` actualisés |
| `message` | `message` de même libellé, précédent absent ou `running` | `status` et `at` actualisés |
| Tout autre cas | — | Nouvelle ligne ; la plus ancienne sort si le tampon est plein |

Le libellé « prolonge » le précédent lorsque, après retrait d’une ellipse finale, il est identique ou commence par lui.

## Réflexion Grok en cours

| Champ | Contrainte |
| --- | --- |
| Tampon | Concaténation des `text` de subtype `delta` (ou subtype absent), au plus 8 192 caractères Unicode |
| Émission `running` | Quand le libellé assaini change |
| Émission `completed` | Sur subtype `completed`, avec le tampon. Rien si le tampon est vide |
| Frame `completed` avec texte | Utilisée seulement si le tampon est vide ou si ce texte prolonge le tampon |

Le tampon est remis à zéro après une fin.

## Dernier message et compte rendu

| Agent | Mémoire | `turn_summary` |
| --- | --- | --- |
| Grok | Dernier texte `assistant` non vide déjà émis | Ce texte s’il existe, sinon `result.result` non vide. Au plus 2 000 caractères après `sanitize_turn_summary` |
| Claude | Dernier bloc `text` | Texte du `result` réussi, avec ou sans seconde étape `message` |
| Antigravity | Texte publié au `DONE` de `agent_response` | Inchangé : aperçu pendant la réponse, texte clos, puis texte du résultat s’il existe |
| Codex | Inchangé | Inchangé |

Un second `message` Grok n’est pas émis sur `result` lorsque le dernier message d’assistant a déjà été émis. Claude et Antigravity sautent ce message seulement lorsque le texte du résultat, après `sanitize_turn_summary`, est égal au message mémorisé.
