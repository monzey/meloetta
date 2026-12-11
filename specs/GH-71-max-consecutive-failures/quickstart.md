# Guide de validation — GH-71

## Prérequis

- Environnement Rust/Cargo et Node.js (fournis par `devenv` ou présents dans le `PATH`).
- Vérifications locales sans ouverture de socket (`github_contract` est exécuté dans le job `test` de `.github/workflows/nix.yml`).

## Scénarios vérifiés

1. **Configuration et validation (`tests/workflow.rs`)** :
   - Absence et `null` -> `None` (illimité).
   - Valeurs positives (`1`, `5`, `u64::MAX`) acceptées.
   - Valeurs invalides (`0`, `-1`, `1.5`, `"five"`, `true`) rejetées.
2. **Orchestration (`tests/orchestration.rs`)** :
   - Plafond atteint sur échecs transitoires consécutifs (`max_failures_reached`, arrêt des relances, tableau de bord, signalement `report_blocked`).
   - Plafond atteint sur échecs CI suivis (`ReviewOutcome::Failed`) et sur séquence mixte transitoire + CI, avec fermeture de `awaiting_review` et extrait `run_url`.
   - Comportement illimité conservé lorsque `max_consecutive_failures` est absent.
   - Exclusions : `agent_quota_exhausted` / `agent_quota_wait`, `slot_unavailable`, `ci_waiting` et `ci_check_unavailable` n’incrémentent pas le compteur.
   - Réinitialisation après `review_ready` + nouvelle révision humaine, et après `local_handoff` + relance manuelle (retrait du marqueur).
   - Rechargement à chaud : abaissement du plafond bloquant une relance en attente sans nouvelle tentative, relèvement/suppression du plafond, et préservation d’un `ci_waiting` en cours.
   - Persistance de reprise (`recovery.rs`) : conservation du compteur exact à travers un redémarrage et rétrocompatibilité d’un fichier sans `consecutive_failures`.
3. **Commentaire de blocage GitHub (`src/adapters/github/publish/tests.rs`)** :
   - Formatage français et marqueur de déduplication pour `max_failures_reached`.
4. **Tableau de bord (`dashboard/src/labels.test.js`)** :
   - Résolution du libellé français pour `max_failures_reached`.

## Commandes de validation locales

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

```sh
npm --prefix dashboard test
```

En CI GitHub Actions : suite complète dans `.github/workflows/nix.yml` (y compris `github_contract` et build du tableau de bord).
