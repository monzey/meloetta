# Contrat — Adaptateur Grok CLI et canal local mutualisé

## 1. Configuration YAML (`WORKFLOW.md`)

```yaml
agent:
  kind: grok # ou codex / antigravity
  fallback: [antigravity, codex] # ordre libre, valeurs distinctes
grok:
  executable: grok # défaut : grok (PATH ou chemin absolu exécutable)
  turn_timeout_ms: 3600000 # défaut : 3600000 (> 0)
  stall_timeout_ms: 300000 # défaut : 300000 (<= 0 désactive)
  model: grok-4 # optionnel, non vide si renseigné
  permission_mode: bypassPermissions # optionnel : default | acceptEdits | auto | dontAsk | bypassPermissions | plan
  sandbox: enabled # optionnel, non vide si renseigné
```

## 2. Invocation de la CLI Grok

- Exécution directe (sans shell) dans `run.cwd`, avec `process_group(0)` et `stdin = null`.
- Arguments :
  `--prompt-file <temp_0600_hors_cwd> --output-format stream-json --cwd <cwd> --no-memory`
  suivis des drapeaux optionnels `--model <model>`, `--permission-mode <permission_mode>`, `--sandbox <sandbox>` uniquement s’ils sont configurés.
- Variables d’environnement transmises (après `env_clear()`, hors `tracker_secret`) :
  `PATH`, `HOME`, `USER`, `LOGNAME`, `LANG`, `LC_ALL`, `TERM`, `GROK_HOME`, `XAI_API_KEY`, `GROK_SANDBOX` (sauf si `grok.sandbox` est configuré), `SSL_CERT_FILE`, `SSL_CERT_DIR`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR`, `DBUS_SESSION_BUS_ADDRESS`.
- Les jetons GitHub (`MELOETTA_GITHUB_TOKEN`, `MELOETTA_GITHUB_PUBLISH_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN`, et le nom de variable du tracker) ne sont jamais transmis.

## 3. Protocole de flux NDJSON (`stream-json`)

- Lignes JSON de 10 MiB max sur `stdout` :
  - Premier objet portant `session_id` (typiquement `{"type":"system","subtype":"init","session_id":"..."}`) -> `SessionEvent::Started`.
  - Événements de progression (`user`, `thinking`, `assistant`, `tool_call`, `retry`, etc.) -> `SessionEvent::Activity`.
  - Compteurs de tokens dans `usage` (camelCase `inputTokens`/`cacheReadTokens`/`cacheWriteTokens`/`outputTokens`/`totalTokens` ou snake_case équivalent) -> `SessionEvent::Metrics`.
  - Événement terminal `{"type":"result","subtype":"success","is_error":false,...}` requis pour une fin réussie.
- Diagnostics `stderr` lus intégralement jusqu’à EOF :
  - Détection prioritaire : `Authentication` > `Permission` > `Quota(reset)` > `Failure`.
  - Échéance de quota extraite de `resets in <durée>` (ex. `1h2m3s`) ou `resets at <RFC3339>`.

## 4. Canal Unix local (`meloetta agent-tool`)

Partagé par Antigravity et Grok via `src/adapters/publication.rs` :

```sh
'<binaire-meloetta>' agent-tool '<socket-unix>' github_publish '<JSON object>'
'<binaire-meloetta>' agent-tool '<socket-unix>' github_review_feedback '{}'
'<binaire-meloetta>' agent-tool '<socket-unix>' github_handoff '<JSON object>'
```

Réponse JSON sur `stdout` : `{"success": true|false, "text": "..."}`.

## 5. Codes de motifs Grok et tableau de bord

- Nom d’agent affiché : `Grok` (clé `grok` dans `agent_kind`, `resumed_from`, `metrics_by_agent`).
- Motifs dédiés :
  - `grok_executable_unavailable`
  - `grok_authentication_required`
  - `grok_permission_denied`
  - `grok_turn_timeout`
  - `grok_diagnostic_error`
  - `grok_missing_result`
  - `grok_result_failed`
  - `grok_exit_failed`
  - `grok_read_failed`
  - `grok_wait_failed`
  - `grok_invalid_json`
  - `grok_invalid_frame`
  - `grok_prompt_file_unavailable`
  - `grok_publication_channel_unavailable`
  - `grok_publication_pending`
