# Recherche — Permissions headless Antigravity et dépannage (GH-36)

## 1. Invocation exacte du pont de publication par Meloetta

- **Source** : `src/adapters/publication.rs` (`Channel::open` et `shell_path`), `package.nix` (`wrapProgram`).
- **Constat** :
  - Meloetta crée un dossier temporaire `mlt-XXXXXX` (`0700`) puis un socket Unix `rpc` à l’intérieur (`canonicalize()?.join("rpc")`), typiquement `/tmp/mlt-XXXXXX/rpc` (ou sous `TMPDIR`).
  - La commande ajoutée au prompt a la forme exacte :
    `'<chemin_meloetta>' agent-tool '<socket>' <outil> '<JSON object>'`
    où `shell_path` encadre toujours le chemin du binaire et celui du socket par des apostrophes simples (`'...'`).
  - Les outils exposés sont `github_publish` (toujours avec `github_publish` actif) et, lorsque `github_publish.review` est activé, `github_review_feedback` et `github_handoff`.
  - Sous Nix (`package.nix`), `wrapProgram "$out/bin/meloetta"` déplace le binaire réel vers `/nix/store/<hash32>-meloetta-<version>/bin/.meloetta-wrapped`. Comme `std::env::current_exe()` lit `/proc/self/exe` sur Linux, le chemin varie à chaque build et se termine par `bin/.meloetta-wrapped` (ou `bin/meloetta` sans wrapper). Pour le binaire statique ou une compilation locale, le chemin absolu correspond à l’emplacement installé (ex. `/home/<utilisateur>/.local/bin/meloetta`).
- **Décision** : Montrer dans `settings.json` une règle `command(regex:...)` ciblée sur le chemin Nix quoté (`'/nix/store/[a-z0-9]{32}-meloetta[^'/]*/bin/(\\.meloetta-wrapped|meloetta)'`), `agent-tool`, le socket temporaire quoté (`'/tmp/mlt-[A-Za-z0-9]+/rpc'`) et uniquement les opérations du pont `(github_publish|github_review_feedback|github_handoff)`, en précisant comment adapter le chemin du binaire (ex. binaire statique dans `~/.local/bin/meloetta`), le répertoire temporaire (`TMPDIR`) et la liste d’opérations (`github_publish` seul sans mode revue).
- **Alternatives écartées** :
  - `command(meloetta)` : ne matche pas un chemin absolu quoté.
  - `command(regex:.*meloetta agent-tool)` : ne matche pas à cause de l’apostrophe fermante sur le premier jeton (chaque jeton est ancré `^(?:pattern)$`) et autoriserait en outre n’importe quel binaire se terminant par `meloetta` ainsi que n’importe quel socket ou outil.

## 2. Moteur de permissions, modes et sandbox Antigravity CLI

- **Source** : Documentation officielle Antigravity (`permissions.md`, `sandbox.md`, `cli/headless.md`) et `src/adapters/antigravity.rs` (`command`, `exchange`, `read_diagnostics`, `blockage`).
- **Constat** :
  - Les règles vivent dans `~/.gemini/antigravity-cli/settings.json` sous `permissions.{allow,ask,deny}` (ou via `/permissions` en session interactive `agy`), au format `action(target)` (`command(prefix)`, `command(regex:pattern)`).
  - Priorité stricte des listes : **`deny > ask > allow`**.
  - Chaque jeton séparé par un espace dans `command(regex:...)` est évalué sur POSIX comme expression régulière ancrée `^(?:pattern)$` ; en présence de constructions shell pouvant masquer une exécution arbitraire (`$(...)`, backticks, `<(...)`, etc.), la CLI désactive la correspondance par préfixe et exige une correspondance exacte sur toute la ligne (sinon `ask`).
  - Modes et priorité : `antigravity.mode` dans `WORKFLOW.md` (livré par GH-67, valeurs `accept-edits` ou `auto`) est transmis via `--mode` et prime sur `agentMode` dans `settings.json`. Depuis `agy` v1.5.7, sans mode configuré, la CLI headless choisit `auto` si disponible et `default` sinon.
  - `accept-edits` approuve les éditions/créations de fichiers dans le workspace et applique la politique effective (`toolPermission` + règles explicites) aux commandes shell.
  - `toolPermission` : `request-review` (défaut hors `auto`), `proceed-in-sandbox` (auto-approuve dans le sandbox, demande en dehors ; se comporte comme `request-review` si le sandbox est indisponible), `strict` et `always-proceed` (priment sur `auto`).
  - Sur Linux, le sandbox terminal repose sur les user namespaces non privilégiés du noyau : s’ils sont absents ou bloqués, le sandbox est indisponible, `auto` n’est pas disponible (repli sur `default`) et `proceed-in-sandbox` se comporte comme `request-review`.
  - En mode headless, une action demandant une approbation est refusée (« soft-denied ») : `agy` imprime un diagnostic sur `stderr` et peut poursuivre puis quitter avec le code de sortie `0`. `src/adapters/antigravity.rs` analyse `stderr` et le flux JSON ; un refus reconnu produit `Outcome::Permanent("antigravity_permission_denied")`.
- **Décision** : Documenter explicitement toute cette chaîne de décision, la priorité `deny > ask > allow`, l’impact des user namespaces Linux, le cas code de sortie `0` + `stderr` et l’effet des wrappers (ex. `rtk`) et préfixes d’environnement.

## 3. Statuts fréquents du tableau de bord et actions de reprise

- **Source** : `dashboard/src/labels.js`, `src/dashboard.rs`, `src/orchestrator.rs`, `src/adapters/github/publish/blocked.rs`, `README.md` (sections existantes GH-69, GH-70, GH-71).
- **Constat** :
  - `antigravity_permission_denied` (« Action refusée par Antigravity ») : échec définitif ; peut poser `github_publish.blocked.label` ; relançable depuis **Détails** ou `POST /api/v1/{issue_identifier}/retry` après correction et retrait du label de blocage.
  - `agent_quota_wait` (« En attente de la disponibilité d’un agent ») : tous les agents configurés dans `agent.kind` / `agent.fallback` sont en cooldown ; la suspension est journalisée par `event = "agent_suspended"` (`agent_kind`, `due_at`, `reset_announced`).
  - `issue_refresh_failed` (« Lecture du ticket impossible ») : échec d’appel API GitHub (réseau, jeton ou rate limit) ; le détail se trouve dans le champ `reason` du journal `event = "refresh_failed"`.
  - `max_failures_reached` (« Plafond d’échecs consécutifs atteint ») : plafond `agent.max_consecutive_failures` atteint ; échec définitif qui peut poser `github_publish.blocked.label` ; action : corriger la cause, retirer le label de blocage éventuel, puis relancer via **Détails** ou `POST /api/v1/{issue_identifier}/retry` (ce qui remet le compteur à zéro).
- **Décision** : Ajouter une section concise `### Dépannage des statuts courants` dans `## Consulter le tableau de bord local` de `README.md`, en utilisant exactement les libellés, noms d’événements, endpoints et liens déjà présents dans `README.md`.
