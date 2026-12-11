# Modèle de données — GH-82

## 1. `Settings` (`src/workflow.rs`)

- **Attributs Serde** : `#[derive(Deserialize)]` (sans `deny_unknown_fields`).
- **Champs** : inchangés (`tracker`, `workspace`, `hooks`, `polling`, `agent`, `codex`, `antigravity`, `grok`, `github_publish`, `server`).
- **Règles** :
  - Les clés YAML top-level non reconnues sont ignorées sans erreur.
  - Le front matter doit rester un objet YAML délimité par `---` ; toute valeur non-map (séquence, scalaire, null) échoue au chargement.
  - Chaque sous-section connue conserve `#[serde(deny_unknown_fields)]`.

## 2. `Provider` (`src/workflow.rs`)

- **Attributs Serde** : `#[derive(Clone, Debug, Deserialize, PartialEq)]` (sans `deny_unknown_fields`).
- **Champs** :
  - `pub repository: String` — requis, validé au format `<owner>/<repo>` (deux segments non vides autorisés par `valid_segment`).
  - `token: String` — requis, validé au format `$ENV_VAR` (préfixe `$`, identifiant ASCII non vide ne commençant pas par un chiffre).
  - `#[serde(flatten)] pub extra: BTreeMap<String, serde_json::Value>` — préserve toutes les clés additionnelles de `tracker.provider` côté cœur.
- **Comparaison** : `PartialEq` compare `repository`, `token` et `extra`, permettant à `Orchestrator::reload_workflow` de détecter toute modification de `tracker.provider`.

## 3. `CodexSettings` (`src/workflow.rs`)

- **Attributs Serde** : `#[derive(Clone, Debug, Deserialize, PartialEq)]`, `#[serde(default, deny_unknown_fields)]`.
- **Champs** :
  - `pub command: String` — défaut `"codex app-server"`, non vide après `trim()` quand `AgentKind::Codex` est configuré.
  - `pub approval_policy: Option<serde_json::Value>` — défaut `None`.
    - Contrainte si `Some`: `Value::String(s)` avec `!s.trim().is_empty() && !s.chars().any(char::is_control)`, OU `Value::Object(map)` avec `!map.is_empty()` et, si `map.get("granular")` existe, sa valeur doit être un `Value::Object` non vide.
  - `pub thread_sandbox: Option<String>` — défaut `None`.
    - Contrainte si `Some`: `!s.trim().is_empty() && !s.chars().any(char::is_control)` (les valeurs non textuelles sont rejetées par la désérialisation).
  - `pub turn_sandbox_policy: Option<serde_json::Value>` — défaut `None`.
    - Contrainte si `Some`: `Value::Object(map)` contenant `"type"` de type `Value::String` non vide sans caractère de contrôle ; si `"writableRoots"` est présent, il doit être un `Value::Array` dont chaque élément est un `Value::String` non vide sans caractère de contrôle.
  - `pub read_timeout_ms: u64` — défaut `5_000`, `> 0` quand Codex est configuré.
  - `pub turn_timeout_ms: u64` — défaut `3_600_000`, `> 0` quand Codex est configuré.
  - `pub stall_timeout_ms: i64` — défaut `300_000`, `<= 0` désactive la détection d’inactivité.

## 4. Résolution protocolaire dans l’adaptateur Codex (`src/adapters/codex.rs`)

| Champ `CodexSettings` | Cible protocole Codex | Valeur si `None` (défaut durci Meloetta) | Valeur si `Some(v)` |
| --- | --- | --- | --- |
| `approval_policy` | `thread/start.params.approvalPolicy` et `turn/start.params.approvalPolicy` | `"never"` | `v` (tel quel) |
| `thread_sandbox` | `thread/start.params.sandbox` | `"workspace-write"` | `v` (tel quel) |
| `turn_sandbox_policy` | `turn/start.params.sandboxPolicy` | `{"type": "workspaceWrite", "writableRoots": [cwd] (+ [cwd/.git] si `github_publish` actif), "networkAccess": false, "excludeSlashTmp": true, "excludeTmpdirEnvVar": true}` | `v` (tel quel) |
