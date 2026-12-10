# Contract — Workspace Lifecycle Hooks

**Référence Symphony**: [SPEC.md §5.3.4, §6.2, §6.4, §9.2, §9.4, §15.3–15.4, §16.5, §17.2](../../../SPEC.md)

## 1. Contrat de configuration (`WORKFLOW.md`)

```yaml
hooks:
  after_create: |
    # Script exécuté une fois à la création du workspace
  before_run: |
    # Script exécuté avant chaque tentative d’agent
  after_run: |
    # Script exécuté après chaque tentative d’agent
  before_remove: |
    # Script exécuté avant la suppression du workspace
  timeout_ms: 60000
```

- La section `hooks` et chacun de ses champs sont optionnels.
- `hooks.timeout_ms` vaut `60000` par défaut et doit être un entier strictement positif (`>= 1`).
- Les clés inconnues dans `hooks` et les valeurs invalides de `hooks.timeout_ms` (`0`, négatives, non entières) font échouer le chargement et le rechargement du workflow.
- Un rechargement à chaud valide applique les nouveaux scripts et le nouveau `timeout_ms` aux exécutions ultérieures.

## 2. Contrat d’exécution

- **Interpréteur** : `bash --noprofile --norc -lc <script>`.
- **Répertoire courant (`cwd`)** : chemin absolu et canonique du workspace du ticket (`<workspace.root>/<workspace_key>`), vérifié sans lien symbolique et confiné sous `workspace.root`.
- **Entrée / sorties** : `stdin` fermé (`/dev/null`), `stdout` et `stderr` capturés dans des tampons bornés puis drainés jusqu’à EOF pour éviter tout blocage.
- **Environnement** : environnement hôte hérité, expurgé de `MELOETTA_GITHUB_PUBLISH_TOKEN` et de la variable d’environnement déclarée dans `tracker.provider.token`.
- **Délai maximal** : `hooks.timeout_ms` appliqué à chaque exécution. À expiration, le groupe de processus complet du hook reçoit `SIGTERM`, puis `SIGKILL` si nécessaire.

## 3. Sémantique des échecs

| Hook | Moment d’exécution | En cas d’échec ou de timeout | Motif orchestrateur |
| --- | --- | --- | --- |
| `after_create` | Uniquement à la création d’un nouveau workspace | Journalisé (`error`), répertoire partiel supprimé, préparation annulée ; ni `before_run`, ni agent, ni `after_run` | `Outcome::Transient("after_create_hook_failed" \| "after_create_hook_timeout")` |
| `before_run` | Avant chaque tentative d’agent, après préparation du workspace | Journalisé (`error`), tentative interrompue ; ni agent ni `after_run` ; workspace conservé | `Outcome::Transient("before_run_hook_failed" \| "before_run_hook_timeout")` |
| `after_run` | Après la fin de la session agent (toute issue, y compris annulation) | Journalisé (`warn`) et ignoré ; l’issue de la tentative reste inchangée | Issue initiale de la tentative conservée |
| `before_remove` | Avant la suppression d’un workspace existant et vérifié | Journalisé (`warn`) et ignoré ; la suppression du workspace se poursuit | Nettoyage mené à terme (`Ok(())`) |

## 4. Contrat de journalisation structurée (JSON sur stderr)

| Événement | Niveau | Champs principaux |
| --- | --- | --- |
| `hook_started` | `INFO` | `hook`, `issue_id`, `issue_identifier`, `path`, `timeout_ms` |
| `hook_completed` | `INFO` | `hook`, `issue_id`, `issue_identifier`, `path`, `duration_ms` |
| `hook_failed` | `ERROR` (`after_create`, `before_run`) / `WARN` (`after_run`, `before_remove`) | `hook`, `issue_id`, `issue_identifier`, `path`, `exit_code`, `signal`, `duration_ms`, `output` (tronqué <= 512 car.), `reason` |
| `hook_timed_out` | `ERROR` (`after_create`, `before_run`) / `WARN` (`after_run`, `before_remove`) | `hook`, `issue_id`, `issue_identifier`, `path`, `timeout_ms`, `duration_ms`, `output` (tronqué <= 512 car.) |
| `hook_cancelled` | `INFO` | `hook`, `issue_id`, `issue_identifier`, `path`, `duration_ms` |
