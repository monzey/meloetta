# Contrat observable — Plafond d’échecs consécutifs (GH-71)

## 1. Configuration `WORKFLOW.md`

```yaml
agent:
  max_consecutive_failures: 5   # optionnel : entier >= 1 (illimité si absent ou null)
```

- Valeurs valides : champ absent, `null`, ou entier strictement positif (`1`, `2`, ..., `u64::MAX`).
- Valeurs rejetées : `0`, entiers négatifs, flottants, chaînes, booléens, champs inconnus sous `agent`.
- Rechargement à chaud :
  - Un rechargement valide applique immédiatement le nouveau plafond (ou sa suppression).
  - Un abaissement à une valeur `<= consecutive_failures` pour une relance en attente hors suivi CI réveille immédiatement la relance pour réconciliation et bascule en `max_failures_reached` sans lancer de nouvelle tentative.
  - Un rechargement invalide journalise `workflow_reload_failed` et conserve la configuration active précédente.

## 2. Motif définitif et journaux structurés

- Code de motif : `max_failures_reached`.
- Journal de blocage (`tracing::error!`) :
  - `event = "attempt_blocked"`
  - `issue_id`, `issue_identifier`, `consecutive_failures`, `limit`, `last_reason`, `reason = "max_failures_reached"` (et `attempt_key`, `session_id`, `agent_kind` lorsqu’une tentative d’agent vient de se terminer).

## 3. Tableau de bord local (`dashboard/src/labels.js`)

- Entrée dans `reasons` :
  - `max_failures_reached: 'Plafond d’échecs consécutifs atteint'`
- État enregistré dans la projection :
  - `last_event` / `last_result` : `{ event: "failed", reason: "max_failures_reached" }`
  - Si l’échec provient du suivi CI (`ReviewOutcome::Failed`), `review.awaiting_review` passe à `false` tout en conservant le dernier état CI observé (`status: "failed"`, `run_url`).

## 4. Signalement sur l’issue GitHub (`github_publish.blocked`)

- Lorsque `github_publish.blocked` est actif et que le service n’est pas en cours d’arrêt (`!shutting_down`), `report_blocked` est appelé avec `reason = "max_failures_reached"`.
- Libellé humain dans le commentaire (`src/adapters/github/publish/blocked.rs`) :
  - `Plafond d’échecs consécutifs atteint (\`max_failures_reached\`)`
- Marqueur de déduplication : `<!-- meloetta:blocked reason=max_failures_reached -->`.
- Extrait transmis si disponible :
  - dernier extrait sanitisé de la tentative lors d’un échec transitoire d’agent ;
  - `run_url` du run CI en échec (ou `pull_url` à défaut) lors d’un échec CI suivi.

## 5. État de reprise (`.meloetta-recovery-*.json`)

- Chaque entrée de `retries` inclut `"consecutive_failures": <u64>` (défaut `0` à la lecture si le champ est absent d’un fichier antérieur).
- Le schéma reste en `version: 1`.
