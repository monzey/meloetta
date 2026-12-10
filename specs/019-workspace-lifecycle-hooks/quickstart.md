# Quickstart — Validation des hooks du cycle de vie des workspaces

**Références** : [spec.md](spec.md) · [data-model.md](data-model.md) · [contracts/workspace-hooks.md](contracts/workspace-hooks.md)

## Prérequis

- Chaîne d’outils Rust / Cargo (via `devenv` ou l’environnement du dépôt) avec `bash` et `git` sur le `PATH`.

## Vérifications automatisées ciblées

1. **Configuration et validation de `hooks` et `hooks.timeout_ms`** :
   ```sh
   cargo test --test workflow
   ```
   Attendu : `hooks` absent ou `{}` donne `timeout_ms = 60000` ; `0`, valeurs négatives, non entières et champs inconnus échouent ; les scripts multilignes et blancs sont normalisés.

2. **Exécution directe des hooks dans `Workspaces`** :
   ```sh
   cargo test --test workspace
   ```
   Attendu :
   - `after_create` s’exécute dans le workspace uniquement à la création ; un échec ou timeout supprime le répertoire partiel et retourne une erreur.
   - `before_run` s’exécute dans le workspace et échoue sur code non nul ou timeout (avec arrêt du groupe de processus).
   - `after_run` s’exécute dans le workspace ; un échec ou timeout est journalisé et ignoré.
   - `before_remove` s’exécute dans un workspace existant appartenant au ticket ; un échec ou timeout est journalisé et n’empêche pas la suppression ; absent ou propriétaire invalide ne lance pas le hook.
   - Les variables de jetons GitHub sont retirées de l’environnement du hook et les sorties volumineuses sont tronquées dans les journaux.

3. **Intégration orchestrateur (blocage, continuation, annulation, nettoyage et rechargement à chaud)** :
   ```sh
   cargo test --test orchestration
   ```
   Attendu :
   - Ordre complet `after_create` -> `before_run` -> agent -> `after_run` -> `before_remove` ; `after_create` non réexécuté sur relance.
   - Échec ou timeout de `after_create` ou `before_run` bloque le lancement de l’agent et planifie une relance.
   - Échec ou timeout de `after_run` laisse l’issue de la tentative (continuation, remise, échec, annulation terminale) se poursuivre.
   - Échec ou timeout de `before_remove` laisse le nettoyage initial, terminal et sur relance supprimer le workspace.
   - Un rechargement à chaud de `WORKFLOW.md` applique les nouveaux scripts et `hooks.timeout_ms` aux exécutions suivantes.

4. **Contrôle complet et formatage** :
   ```sh
   cargo fmt --all -- --check
   cargo test --lib --bins --tests
   ```
   (Si le bac à sable interdit les sockets TCP locaux, exclure uniquement `github_contract` et exécuter toutes les autres cibles.)
