# Data Model — Exécuter les hooks du cycle de vie des workspaces

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-10

## Entités et contraintes de validation

### `HooksSettings` (`src/workflow.rs`)

Section optionnelle `hooks` de `Settings` (`#[serde(default, deny_unknown_fields)]`).

| Champ | Type | Défaut | Contraintes |
| --- | --- | --- | --- |
| `after_create` | `Option<String>` | `None` | Chaîne multiligne optionnelle ou `null` ; une chaîne vide ou blanche est normalisée à `None`. |
| `before_run` | `Option<String>` | `None` | Chaîne multiligne optionnelle ou `null` ; une chaîne vide ou blanche est normalisée à `None`. |
| `after_run` | `Option<String>` | `None` | Chaîne multiligne optionnelle ou `null` ; une chaîne vide ou blanche est normalisée à `None`. |
| `before_remove` | `Option<String>` | `None` | Chaîne multiligne optionnelle ou `null` ; une chaîne vide ou blanche est normalisée à `None`. |
| `timeout_ms` | `u64` | `60_000` | Entier strictement positif (`>= 1`). `0`, valeurs négatives, flottants ou chaînes font échouer `Workflow::parse`. |

### `HookKind` (`src/workspace.rs`)

Énumération des quatre points d’extension :

- `AfterCreate` (`"after_create"`) — bloquant à la création (`created_now = true`).
- `BeforeRun` (`"before_run"`) — bloquant avant le lancement de l’agent.
- `AfterRun` (`"after_run"`) — non bloquant après la fin de la session agent.
- `BeforeRemove` (`"before_remove"`) — non bloquant avant la suppression du workspace.

### `Workspaces` (`src/workspace.rs`)

Étendu avec :

- `hooks: HooksSettings` — configuration de hooks appliquée aux opérations du workspace (défaut : aucun hook, `timeout_ms = 60_000`).
- `removed_env: Vec<String>` — noms de variables d’environnement sensibles à retirer des processus hooks (en plus de `MELOETTA_GITHUB_PUBLISH_TOKEN`).

### `HookError` (`src/workspace.rs`)

Erreur interne encapsulée dans `io::Error` pour distinguer précisément les échecs de hooks dans `Orchestrator` :

- `Failed { hook: HookKind, reason: String }` (`io::ErrorKind::Other`)
- `TimedOut { hook: HookKind, timeout_ms: u64 }` (`io::ErrorKind::TimedOut`)

## Transitions du cycle de vie d’une tentative et d’un workspace

```text
[Nouveau ticket]
  -> git clone dans staging -> rename vers <root>/<key>
  -> si after_create configuré :
       - succès -> écrire OWNER -> log workspace_created -> [Workspace prêt]
       - échec / timeout / annulation -> log erreur -> remove_dir_all(<root>/<key>) -> échec préparation (pas de before_run / agent / after_run)
  -> sinon -> écrire OWNER -> log workspace_created -> [Workspace prêt]

[Workspace existant]
  -> vérifier no_symlinks + ownership -> [Workspace prêt] (after_create ignoré)

[Workspace prêt -> Lancement tentative]
  -> si before_run configuré :
       - succès -> lancer agent
       - échec / timeout -> log erreur -> Outcome::Transient("before_run_hook_failed" | "before_run_hook_timeout") (pas d’agent, pas d’after_run, workspace conservé)
       - annulation -> Outcome::Cancelled (pas d’agent, pas d’after_run)
  -> sinon -> lancer agent

[Fin de session agent (toute issue : Completed, LocalHandoff, HandedOff, ReviewReady, Transient, Permanent, QuotaExhausted, PublicationPending, Cancelled)]
  -> si after_run configuré et workspace valide :
       - exécuter avec timeout_ms (non interrompu par cancellation)
       - succès -> log hook_completed
       - échec / timeout -> log warn + ignorer
  -> conserver l’issue initiale de la tentative -> SessionEvent::Finished

[Nettoyage terminal (démarrage, réconciliation, relance)]
  -> vérifier no_symlinks
  -> si staging cleanup déjà présent -> terminer suppression sans relancer before_remove
  -> si workspace absent -> Ok(()) sans before_remove
  -> vérifier ownership (échec -> erreur, pas de before_remove, pas de suppression)
  -> si before_remove configuré :
       - exécuter avec timeout_ms
       - succès -> log hook_completed
       - échec / timeout -> log warn + ignorer
  -> revérifier no_symlinks -> déplacer vers staging et supprimer complètement
```
