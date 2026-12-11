# Recherche technique — GH-82

## 1. Tolérance aux clés inconnues (`SPEC.md` §5.3 & §5.3.1)

- **Décision** :
  - Retirer `#[serde(deny_unknown_fields)]` de `Settings` afin que les clés top-level inconnues du front matter YAML (ex. `worker`, extensions futures) soient ignorées à la désérialisation.
  - Retirer `#[serde(deny_unknown_fields)]` de `Provider` et ajouter `#[serde(flatten)] pub extra: BTreeMap<String, serde_json::Value>` pour préserver les clés additionnelles de `tracker.provider` dans la couche cœur.
  - Conserver `#[serde(deny_unknown_fields)]` sur toutes les autres sections configurées par Meloetta (`TrackerSettings`, `WorkspaceSettings`, `HooksSettings`, `Polling`, `AgentSettings`, `CodexSettings`, `AntigravitySettings`, `GrokSettings`, `GitHubPublishSettings`, `GitHubReviewSettings`, `GitHubBlockedSettings`, `ServerSettings`).
- **Justification** :
  - Répond exactement à `SPEC.md` §5.3 (*« Unknown keys SHOULD be ignored for forward compatibility »*) et §5.3.1 (*« Core Symphony MUST preserve unknown keys »*).
  - Utiliser `BTreeMap<String, serde_json::Value>` évite d’exposer `yaml_serde` dans l’API publique de `meloetta` tout en offrant un ordre déterministe et un type déjà utilisé dans le reste de la bibliothèque (`serde_json::Value`).
  - `Provider` passe de `#[derive(Deserialize, PartialEq, Eq)]` à `#[derive(Clone, Debug, Deserialize, PartialEq)]` car `serde_json::Value` implémente `PartialEq` mais pas `Eq` ; le seul site de comparaison (`src/orchestrator.rs`: `settings.provider != previous.provider`) n’exige que `PartialEq`.
- **Alternatives écartées** :
  - Simplement retirer `deny_unknown_fields` sur `Provider` sans champ `extra` : cela ignorerait les clés au lieu de les préserver, en deçà du `MUST preserve` de §5.3.1.
  - Retirer `deny_unknown_fields` sur toutes les sous-sections : cela masquerait les fautes de frappe dans les sections connues (`hooks`, `codex`, `github_publish`, etc.), en contradiction avec le ticket.

## 2. Schéma réel `codex app-server` et validation pass-through (`SPEC.md` §5.3.6)

Inspection effectuée via `codex app-server generate-json-schema` (`v2/ThreadStartParams.json` et `v2/TurnStartParams.json`) :

- **`AskForApproval` (`approvalPolicy` dans `thread/start` et `turn/start`)** :
  - Soit une chaîne (`"untrusted" | "on-request" | "never"`),
  - Soit un objet `{ "granular": { "mcp_elicitations": bool, "rules": bool, "sandbox_approval": bool, ... } }`.
- **`SandboxMode` (`sandbox` dans `thread/start`)** :
  - Une chaîne (`"read-only" | "workspace-write" | "danger-full-access"`).
- **`SandboxPolicy` (`sandboxPolicy` dans `turn/start`)** :
  - Un objet tagué par une clé requise `"type"` chaîne non vide (`"dangerFullAccess"`, `"readOnly"`, `"externalSandbox"`, `"workspaceWrite"`, cette dernière portant optionnellement `"writableRoots": string[]`, `"networkAccess": bool`, `"excludeSlashTmp": bool`, `"excludeTmpdirEnvVar": bool`).

- **Décision** :
  - Typer `CodexSettings` avec :
    - `approval_policy: Option<serde_json::Value>`
    - `thread_sandbox: Option<String>`
    - `turn_sandbox_policy: Option<serde_json::Value>`
  - Valider la forme de base à la lecture de `WORKFLOW.md` dès qu’un champ est `Some(...)` (quelle que soit la valeur de `agent.kind`), sans verrouiller une liste fermée d’énumérations futures :
    - `approval_policy` : chaîne non vide sans caractère de contrôle, ou objet non vide (et si la clé `"granular"` est présente, elle doit être un objet non vide).
    - `thread_sandbox` : chaîne non vide sans caractère de contrôle (`Option<String>` rejette aussi automatiquement les nombres, booléens, tableaux et objets).
    - `turn_sandbox_policy` : objet contenant `"type"` chaîne non vide sans caractère de contrôle ; si `"writableRoots"` est présent, il doit être un tableau de chaînes non vides sans caractère de contrôle.
- **Justification** :
  - Respecte la recommandation explicite de `SPEC.md` §5.3.6 (*« Implementors SHOULD treat them as pass-through Codex config values rather than relying on a hand-maintained enum »*) tout en rejetant immédiatement les valeurs vides ou structurellement incohérentes avec le schéma JSON de `codex app-server`.
- **Alternatives écartées** :
  - Une énumération Rust fermée pour chaque politique : bloquerait toute nouvelle valeur introduite par une version future de `codex app-server`.
  - Aucune validation locale : laisserait passer des valeurs manifestement invalides (ex. `approval_policy: 123`, `thread_sandbox: ""`, `turn_sandbox_policy: {}`) jusqu’au lancement effectif du sous-processus Codex.

## 3. Préservation des défauts durcis et interaction avec `github_publish`

- **Décision** :
  - Si `codex.approval_policy` est `None`, transmettre `"never"` dans `thread/start` et `turn/start`.
  - Si `codex.thread_sandbox` est `None`, transmettre `"workspace-write"` dans `thread/start`.
  - Si `codex.turn_sandbox_policy` est `None`, construire l’objet durci historique :
    `{"type": "workspaceWrite", "writableRoots": [<cwd>, (<cwd>/.git si publisher actif)], "networkAccess": false, "excludeSlashTmp": true, "excludeTmpdirEnvVar": true}`.
  - Si `codex.turn_sandbox_policy` est `Some(policy)`, le transmettre tel quel dans `turn/start` (sans injecter arbitrairement `writableRoots` dans une politique potentiellement `readOnly` ou `dangerFullAccess` ou personnalisée).
- **Justification** :
  - Préserve à l’identique la posture durcie actuelle de Meloetta (y compris `<cwd>/.git` pour `github_publish` avec la politique par défaut) tout en donnant un contrôle pass-through fidèle lorsque l’opérateur fournit une politique explicite.

## 4. Rechargement à chaud (`SPEC.md` §6.2–6.3)

- **Décision** : Réutiliser le chemin existant `Orchestrator::reload_workflow` -> `Workflow::parse_at` -> `(source.configure)(&workflow)` qui reconstruit `Codex::new(config.codex.clone(), ...)`.
- **Justification** : Aucune modification supplémentaire de `src/orchestrator.rs` n’est nécessaire ; les sessions en cours conservent leur instantané cloné de `CodexSettings` (`SPEC.md` §6.2), les tentatives suivantes reçoivent les nouveaux réglages, et un rechargement invalide conserve la dernière configuration valide. Un test d’intégration dédié dans `tests/codex_contract.rs` validera cette chaîne complète avec `Orchestrator::from_workflow` et `Codex`.

## 5. Restrictions volontaires du profil Meloetta (`SPEC.md` §5.2, §5.3.1, §5.3.3, §15.5)

- **Décision** : Conserver et documenter explicitement dans `README.md` et `SPEC.md` les quatre restrictions volontaires de Meloetta :
  1. Front matter YAML `---` requis (évite un démarrage accidentel avec une configuration vide).
  2. `tracker.required_labels` non vide (durcissement `SPEC.md` §15.5 pour éviter d’orchestrer automatiquement chaque issue ouverte d’un dépôt GitHub).
  3. `workspace.root` obligatoire sans défaut implicite `<system-temp>/symphony_workspaces` (choix explicite de la racine isolée hors `workspace.source`, avec expansion `~` / `$VAR` et résolution relative au fichier `WORKFLOW.md`).
  4. `workspace.source` obligatoire (profil Git de Meloetta clonant un dépôt source local par ticket sans le modifier).
- **Justification** : Aligne la documentation sur le principe I de la constitution et les recommandations de durcissement §15.5 sans affaiblir la sécurité opérationnelle existante.
