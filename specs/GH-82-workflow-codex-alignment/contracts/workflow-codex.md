# Contrat — Schéma `WORKFLOW.md` et protocole Codex app-server (GH-82)

## 1. Compatibilité ascendante du front matter YAML

### Clés top-level inconnues (`SPEC.md` §5.3)

Un fichier `WORKFLOW.md` contenant des sections d’extension top-level non reconnues par Meloetta DOIT se charger sans erreur :

```yaml
---
tracker:
  kind: github
  provider:
    repository: owner/repo
    token: $MELOETTA_GITHUB_TOKEN
  required_labels: [meloetta]
workspace:
  root: /tmp/workspaces
  source: .
worker:
  ssh_hosts: [build-1.internal]
  max_concurrent_agents_per_host: 2
future_extension: true
---
```

### Clés additionnelles dans `tracker.provider` (`SPEC.md` §5.3.1)

Les clés supplémentaires dans `tracker.provider` sont préservées dans `workflow.settings.tracker.provider.extra` sans perturber la validation des champs GitHub requis (`repository`, `token`) :

```yaml
tracker:
  kind: github
  provider:
    repository: owner/repo
    token: $MELOETTA_GITHUB_TOKEN
    endpoint: https://api.github.example
    custom_flags:
      strict: true
```

### Rejet strict sur les sections gérées par Meloetta

Les clés inconnues et types invalides dans `tracker`, `workspace`, `hooks`, `polling`, `agent`, `codex`, `antigravity`, `grok`, `github_publish`, `github_publish.review`, `github_publish.blocked` et `server` restent rejetés au chargement et au rechargement.

## 2. Configuration `codex` pass-through (`SPEC.md` §5.3.6 & §6.4)

```yaml
codex:
  command: codex app-server
  # Optionnels — les défauts durcis Meloetta s’appliquent si omis ou null :
  approval_policy: never
  thread_sandbox: workspace-write
  turn_sandbox_policy:
    type: workspaceWrite
    writableRoots: [/chemin/vers/workspace]
    networkAccess: false
    excludeSlashTmp: true
    excludeTmpdirEnvVar: true
  read_timeout_ms: 5000
  turn_timeout_ms: 3600000
  stall_timeout_ms: 300000
```

Exemples de formes valides additionnelles conformes au schéma `codex app-server` :

- `codex.approval_policy`:
  - `"on-request"`, `"untrusted"`, `"never"`, ou toute chaîne future non vide sans caractère de contrôle ;
  - objet structuré non vide, par exemple :
    ```yaml
    codex:
      approval_policy:
        granular:
          sandbox_approval: true
          rules: false
          mcp_elicitations: false
    ```
- `codex.thread_sandbox`: `"read-only"`, `"workspace-write"`, `"danger-full-access"`, ou toute chaîne future non vide sans caractère de contrôle.
- `codex.turn_sandbox_policy`:
  - `{"type": "readOnly", "networkAccess": false}`
  - `{"type": "dangerFullAccess"}`
  - `{"type": "externalSandbox", "networkAccess": "restricted"}`
  - `{"type": "workspaceWrite", "writableRoots": ["/abs/path"], "networkAccess": true}`

Exemples de formes rejetées avec erreur explicite :

- `codex.approval_policy`: `""`, `"   "`, `123`, `true`, `[]`, `{}`, `{"granular": null}`, `{"granular": {}}`, `{"granular": "yes"}`, chaîne avec `\n`.
- `codex.thread_sandbox`: `""`, `"   "`, `123`, `true`, `[]`, `{}`, chaîne avec `\n`.
- `codex.turn_sandbox_policy`: `"workspaceWrite"`, `123`, `true`, `[]`, `{}`, `{"networkAccess": false}`, `{"type": ""}`, `{"type": 1}`, `{"type": "workspaceWrite", "writableRoots": "/tmp"}`, `{"type": "workspaceWrite", "writableRoots": [""]}`.

## 3. Requêtes JSON-RPC envoyées à `codex app-server`

- **`thread/start`** :
  ```json
  {
    "cwd": "<cwd>",
    "approvalPolicy": "<approval_policy ou 'never'>",
    "sandbox": "<thread_sandbox ou 'workspace-write'>",
    "ephemeral": true
  }
  ```
  (+ `"dynamicTools": [...]` si `github_publish` est actif).
- **`turn/start`** (premier tour et tours de continuation) :
  ```json
  {
    "cwd": "<cwd>",
    "threadId": "<thread_id>",
    "approvalPolicy": "<approval_policy ou 'never'>",
    "sandboxPolicy": "<turn_sandbox_policy ou politique durcie par défaut>",
    "input": [{"type": "text", "text": "<prompt>", "text_elements": []}]
  }
  ```
- **Politique par défaut `sandboxPolicy`** (quand `codex.turn_sandbox_policy` est omis ou `null`) :
  - Sans `github_publish` : `writableRoots: ["<cwd>"]`.
  - Avec `github_publish` : `writableRoots: ["<cwd>", "<cwd>/.git"]`.
  - Dans les deux cas : `"type": "workspaceWrite"`, `"networkAccess": false`, `"excludeSlashTmp": true`, `"excludeTmpdirEnvVar": true`.
- **Demandes d’approbation initiées par le serveur** : Meloetta s’exécutant en mode headless, toute requête `item/commandExecution/requestApproval` ou `item/fileChange/requestApproval` reçoit immédiatement `{"decision": "decline"}` sans bloquer la session (`SPEC.md` §10.5).
