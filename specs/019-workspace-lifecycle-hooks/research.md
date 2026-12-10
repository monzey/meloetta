# Research — Exécuter les hooks du cycle de vie des workspaces

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-10

## 1. Shell d’exécution et environnement des hooks

- **Decision**: Exécuter chaque hook configuré via `bash --noprofile --norc -lc <script>` avec `current_dir(workspace_path)`, en héritant de l’environnement hôte tout en retirant explicitement la variable du jeton tracker (`tracker.provider.token_name()`) et `MELOETTA_GITHUB_PUBLISH_TOKEN`.
- **Rationale**:
  - Symphony §9.4 recommande `sh -lc <script>` ou `bash -lc <script>` sur POSIX.
  - `package.nix` empaquette explicitement `bash` et `git` dans `nativeCheckInputs` et `wrapProgram --prefix PATH`.
  - `--noprofile --norc` (déjà utilisé dans `src/adapters/codex.rs`) évite que `/etc/profile` ou `~/.bash_profile` écrase le `PATH` (notamment sous NixOS / tests) ou pollue stdout/stderr.
  - Contrairement aux adaptateurs d’agents qui utilisent une liste blanche restreinte, les hooks opérateurs de `WORKFLOW.md` (Symphony §15.4) peuvent invoquer des outils de build hôtes (`nix`, `devenv`, `cargo`, `npm`, etc.) ; hériter de l’environnement tout en supprimant les jetons GitHub du service concilie compatibilité et isolation des secrets (§15.3).
- **Alternatives considered**:
  - `env_clear()` avec liste blanche minimale : risquerait de casser les outils de build configurés dans l’environnement hôte de l’opérateur.
  - `sh -lc <script>` sans `--noprofile` : peut être altéré par `/etc/profile` et ne garantit pas la présence de `sh` via `package.nix` autant que `bash`.

## 2. Ordre de création du workspace et gestion d’échec de `after_create`

- **Decision**: Cloner dans un répertoire temporaire `.meloetta-*`, renommer le répertoire vers le chemin final `<root>/<workspace_key>`, exécuter `after_create` dans ce chemin final, puis écrire `.git/meloetta-owner` et émettre `workspace_created`. Si `after_create` échoue, dépasse le délai ou est annulé, supprimer le répertoire final avant de retourner l’erreur.
- **Rationale**:
  - Symphony §9.4 exige que le répertoire courant (`cwd`) soit le répertoire du workspace lui-même (et non un nom temporaire `.meloetta-*` qui fausserait `$PWD` ou les outils mémorisant un chemin absolu).
  - Différer l’écriture de `.git/meloetta-owner` après la réussite de `after_create` garantit que `git_overview` ne considère jamais une copie en cours d’initialisation comme prête.
  - Supprimer le répertoire partiellement créé en cas d’échec (autorisé par Symphony §9.3) évite qu’une tentative suivante réutilise un workspace incomplet sans relancer `after_create`.
- **Alternatives considered**:
  - Exécuter `after_create` dans le répertoire temporaire de staging avant `rename` : violerait le contrat `cwd == workspace_path`.
  - Conserver le répertoire en cas d’échec de `after_create` : la tentative suivante verrait `created_now = false` et sauterait `after_create`.

## 3. Classification des échecs de hooks bloquants (`after_create` et `before_run`)

- **Decision**: Retourner `Outcome::Transient` avec des motifs explicites (`after_create_hook_failed`, `after_create_hook_timeout`, `before_run_hook_failed`, `before_run_hook_timeout`) pour les échecs et dépassements de délai des hooks bloquants, tout en conservant `Outcome::Permanent("workspace_preparation_failed")` pour les erreurs structurelles de workspace (lien symbolique, propriétaire invalide, échec de clone).
- **Rationale**:
  - Symphony §10.7, §16.5 et §16.6 prescrivent qu’un échec de workspace ou de `before_run` fait échouer la tentative et déclenche la file de relance avec backoff exponentiel de l’orchestrateur.
  - Dans Meloetta, `Outcome::Permanent` insère le ticket dans `blocked` jusqu’au redémarrage (même après un rechargement de `WORKFLOW.md`). Utiliser `Outcome::Transient` permet à la fois de bloquer la tentative courante (sans lancer l’agent) et de reprendre automatiquement si une panne externe ou une erreur de script dans `WORKFLOW.md` est corrigée à chaud (§6.2).
- **Alternatives considered**:
  - `Outcome::Permanent` pour `after_create` / `before_run` : empêcherait toute reprise après rechargement à chaud de `WORKFLOW.md` et dévierait de Symphony §16.5–16.6.

## 4. Terminaison du groupe de processus, vidage des flux et troncature des journaux

- **Decision**: Lancer chaque hook dans son propre groupe de processus (`process_group(0)`, `kill_on_drop(true)`), drainer `stdout` et `stderr` en parallèle dans des tampons bornés (4096 octets conservés par flux, le reste vidé vers `/dev/null` en mémoire) et réutiliser `crate::adapters::terminate` (`SIGTERM` puis `SIGKILL` au groupe `-pgid`) en cas de timeout ou d’annulation. Tronquer la sortie journalisée à 512 caractères.
- **Rationale**:
  - Évite tout interblocage sur tampon de pipe plein lorsqu’un hook produit beaucoup de sortie.
  - Garantit l’arrêt des sous-processus descendants (ex. `sleep`, scripts enfants) lors d’un dépassement de `hooks.timeout_ms`.
  - Respecte Symphony §15.4 (troncature des sorties dans les journaux et timeout obligatoire) sans dupliquer de code `unsafe libc::kill`.
- **Alternatives considered**:
  - `child.kill()` seul : ne tue que le shell parent et laisse des sous-processus orphelins ouverts sur les descripteurs de sortie.

## 5. Exécution asynchrone de `before_remove` et rechargement à chaud

- **Decision**: Rendre `Workspaces::cleanup` asynchrone, vérifier le chemin et la propriété avant d’exécuter `before_remove` (best-effort, borné par `hooks.timeout_ms`), puis procéder à la suppression sécurisée même si le hook échoue ou expire. Dans `Orchestrator`, appliquer systématiquement `self.workflow.settings.hooks` (et le nom du secret tracker courant) avant toute préparation, exécution ou nettoyage.
- **Rationale**:
  - Tous les appelants de `Workspaces::cleanup` (`Orchestrator::cleanup_terminal_workspaces`, `event`, `can_start`/`dispatch`, `retry_due`, et les tests) opèrent déjà dans des fonctions asynchrones.
  - Injecter `self.workflow.settings.hooks` depuis l’orchestrateur garantit le rechargement à chaud (§5.3.4, §6.2) même lorsque `retry.context.workspaces` ou `run.workspaces` a été cloné avant une modification de `WORKFLOW.md`.
- **Alternatives considered**:
  - Exécuter `before_remove` de façon bloquante via `std::process::Command` : bloquerait un thread worker Tokio pendant jusqu’à `hooks.timeout_ms` et compliquerait l’arrêt propre.
