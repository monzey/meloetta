# Modèle de données — Adaptateur Grok CLI

## Entités et structures

### `AgentKind` (`src/workflow.rs`)

Énumération des moteurs d’agent reconnus par le workflow :

- `Codex` (`codex`, défaut)
- `Antigravity` (`antigravity`)
- `Grok` (`grok`)
- `Unknown` (tout autre nom, rejeté à la validation)

Règles :
- `agent.kind` et chaque élément de `agent.fallback` doivent être distincts et différents de `Unknown`.
- `as_str()` renvoie `"grok"` pour `AgentKind::Grok`, utilisé dans les journaux (`agent_kind`) et la clé `metrics_by_agent` du tableau de bord.

### `GrokSettings` (`src/workflow.rs`)

Section YAML optionnelle `grok:` (`#[serde(default, deny_unknown_fields)]`) :

| Champ | Type | Défaut | Validation (quand `grok` figure dans la préférence) |
| --- | --- | --- | --- |
| `executable` | `PathBuf` | `"grok"` | Précontrôle : chemin absolu exécutable ou nom simple résolu dans `PATH` et exécutable (`faccessat(..., X_OK)`) |
| `turn_timeout_ms` | `u64` | `3_600_000` | Strictement positif (`> 0`) |
| `stall_timeout_ms` | `i64` | `300_000` | Désactivé si `<= 0` |
| `model` | `Option<String>` | `None` | Si présent, chaîne non vide après `trim()` |
| `permission_mode` | `Option<String>` | `None` | Si présent, une valeur parmi `default`, `acceptEdits`, `auto`, `dontAsk`, `bypassPermissions`, `plan` |
| `sandbox` | `Option<String>` | `None` | Si présent, chaîne non vide après `trim()` |

### `Grok` (`src/adapters/grok.rs`)

Adaptateur interne implémentant `crate::agent::Agent` :
- `executable: PathBuf` (chemin résolu et validé au précontrôle)
- `tracker_secret: Arc<str>`
- `turn_timeout: Duration`
- `model: Option<Arc<str>>`
- `permission_mode: Option<Arc<str>>`
- `sandbox: Option<Arc<str>>`
- `publisher: Option<Arc<Publisher>>`

### `Channel` (`src/adapters/publication.rs`)

Canal Unix local mutualisé entre Antigravity et Grok :
- Répertoire temporaire `0700` (`mlt-*`) + socket Unix `rpc`
- Instructions générées pour l’agent (`Antigravity` ou `Grok`) avec la commande `<binaire> agent-tool <socket> <outil> '<JSON>'`
- Nettoyage automatique à la destruction du `Channel`

## Transitions et issues d’une tentative Grok

1. **Démarrage** : validation de `cwd` canonique, ouverture éventuelle du `Channel`, création du fichier de prompt temporaire `0600` hors de `cwd`, lancement direct de `grok` dans son propre groupe de processus.
2. **Flux actif** :
   - Premier événement portant `session_id` -> `SessionEvent::Started`
   - Événements `user`, `thinking`, `assistant`, `tool_call`, `retry`, `result`, etc. -> `SessionEvent::Activity` (enregistré `agent_activity` au tableau de bord)
   - Compteurs de tokens exploitables -> `SessionEvent::Metrics` (cumulé dans `metrics_by_agent["grok"]` et `agent_totals`)
3. **Fin et classification** :
   - Annulation (`stop`) -> arrêt du groupe de processus (`SIGTERM` puis `SIGKILL`) -> `Outcome::Cancelled`
   - Délai de tour (`turn_timeout_ms`) -> arrêt du groupe de processus -> `Outcome::Transient("grok_turn_timeout")`
   - Inactivité (`stall_timeout_ms`) -> orchestrateur signale `stop` avec `StopReason::Stalled` -> `Outcome::Transient("agent_stalled")`
   - Authentification manquante -> `Outcome::Permanent("grok_authentication_required")`
   - Refus de permission -> `Outcome::Permanent("grok_permission_denied")`
   - Quota / limite d’usage -> `Outcome::QuotaExhausted(Option<OffsetDateTime>)` -> suspension de `Grok` et bascule immédiate vers le prochain agent disponible dans `agent.preference()`
   - Flux invalide / tronqué / résultat en erreur / diagnostic d’erreur / sortie non nulle -> motif Grok dédié (`grok_invalid_json`, `grok_invalid_frame`, `grok_missing_result`, `grok_result_failed`, `grok_diagnostic_error`, `grok_exit_failed`)
   - Remise GitHub réussie via `agent-tool` -> `Outcome::HandedOff` ou `Outcome::ReviewReady`
   - Publication active sans remise complète -> `Outcome::Transient(review_retry)` ou `Outcome::Transient("grok_publication_pending")` / `Outcome::PublicationPending`
   - Sans publication configurée, fin réussie -> `Outcome::LocalHandoff` (marqueur `.git/meloetta-local-handoff`)
