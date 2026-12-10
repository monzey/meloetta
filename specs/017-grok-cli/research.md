# Recherche technique — Adaptateur Grok CLI

## 1. Format de sortie structurée headless (`--output-format stream-json`)

- **Décision** — Utiliser `--output-format stream-json` avec `--prompt-file <fichier>`, `--cwd <copie>`, `--no-memory`, et les options facultatives `--model`, `--permission-mode` et `--sandbox`.
- **Justification** — Vérifié sur la CLI Grok Build installée (`grok 1.0.106`) :
  - `stream-json` émet dès la première ligne `{"type":"system","subtype":"init","session_id":"...","cwd":"...","model":"...","permissionMode":"..."}`, ce qui permet d’émettre immédiatement `SessionEvent::Started` contrairement à `streaming-json` qui ne fournit `sessionId` que sur l’événement final `end`.
  - Les événements intermédiaires (`user`, `thinking`, `assistant`, `tool_call`, `retry`) maintiennent l’activité (`SessionEvent::Activity`) pour la surveillance `stall_timeout_ms`.
  - L’événement final `{"type":"result","subtype":"success","is_error":false,"duration_ms":...,"session_id":"...","usage":{"inputTokens":...,"outputTokens":...,"cacheReadTokens":...,"cacheWriteTokens":...,"reasoningTokens":...}}` porte les compteurs finaux.
  - En cas d’échec, d’annulation, d’interruption par hook ou d’atteinte de `--max-turns`, `stream-json` n’émet aucune ligne `result`, écrit le diagnostic sur `stderr` et quitte avec un code non nul.
  - L’extracteur de compteurs prend en charge à la fois les noms camelCase natifs de `stream-json` (`inputTokens`, `cacheReadTokens`, `cacheWriteTokens`, `outputTokens`, `totalTokens`) et les variantes snake_case (`input_tokens`, `cache_read_input_tokens`, `cache_creation_input_tokens`, `output_tokens`, `total_tokens`), en calculant `input_tokens = inputTokens + cacheReadTokens + cacheWriteTokens` et `total_tokens = input_tokens + output_tokens` lorsque `totalTokens`/`total_tokens` n’est pas fourni, conformément à la politique de comptage documentée par Grok (`total_tokens = uncached_input + cache_read + cache_write + output`, `reasoningTokens` étant déjà inclus dans `outputTokens`).
- **Alternatives écartées** :
  - `streaming-json` : ne publie `sessionId` qu’à la toute fin dans `end`, empêchant la corrélation des journaux et du tableau de bord dès le début de la session.
  - `streaming-messages-json` : remplit à `0` les compteurs de tokens manquants ou incomplets (impossible de distinguer l’absence de mesure d’un zéro réel).
  - `json` : n’émet aucune activité intermédiaire avant la fin, rendant `stall_timeout_ms` inopérant.

## 2. Transmission sûre du prompt (`--prompt-file`)

- **Décision** — Écrire le prompt rendu dans un fichier temporaire créé hors de la copie du ticket (`std::env::temp_dir()`) avec des permissions strictes `0600` (`tempfile::Builder`), le passer à `grok --prompt-file <chemin>`, passer `stdin` à `Stdio::null()`, puis supprimer le fichier dès la fin de la tentative via `Drop` (après arrêt éventuel du groupe de processus).
- **Justification** — Évite les limites `ARG_MAX`, n’expose pas le prompt dans la ligne de commande (`ps` / `/proc/<pid>/cmdline`), ne pollue pas l’arbre Git de la copie de travail et garantit le nettoyage même en cas d’annulation ou de timeout.
- **Alternatives écartées** :
  - `-p <prompt>` : exposé dans `/proc/<pid>/cmdline` et soumis à `ARG_MAX`.
  - `stdin` (`-p -`) : le ticket demande explicitement `--prompt-file` sur un fichier temporaire `0600` hors de la copie.

## 3. Filtrage de l’environnement et sécurité des jetons GitHub

- **Décision** — Lancer `grok` directement sans shell (`tokio::process::Command::new(&self.executable)`), dans son propre groupe de processus (`process_group(0)` + `kill_on_drop(true)`), avec `env_clear()` puis une liste blanche stricte : `PATH`, `HOME`, `USER`, `LOGNAME`, `LANG`, `LC_ALL`, `TERM`, `GROK_HOME`, `XAI_API_KEY`, `GROK_SANDBOX` (omis si `grok.sandbox` est configuré dans le workflow), `SSL_CERT_FILE`, `SSL_CERT_DIR`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR`, `DBUS_SESSION_BUS_ADDRESS`, en excluant systématiquement la variable `tracker_secret` du workflow.
- **Justification** — Garantit qu’aucun jeton GitHub (`MELOETTA_GITHUB_TOKEN`, `MELOETTA_GITHUB_PUBLISH_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN` ou nom personnalisé de `tracker.provider.token`) ne peut atteindre le sous-processus, tout en préservant l’authentification `grok login` (`~/.grok` / `GROK_HOME`) et `XAI_API_KEY`.
- **Alternatives écartées** :
  - Liste noire (`env_remove`) : fragile face à de nouvelles variables sensibles.

## 4. Mutualisation du canal Unix local de publication

- **Décision** — Déplacer `src/adapters/antigravity/publication.rs` vers `src/adapters/publication.rs` et paramétrer `Channel::open(agent_label: &str, review: bool)` afin qu’Antigravity et Grok réutilisent le même protocole `meloetta agent-tool <socket> <outil> '<JSON>'`, la même fonction `answer` et le même client `request_publication`.
- **Justification** — Évite toute duplication du serveur Unix et des garde-fous de taille/délai tout en préservant le contrat existant pour Antigravity et en exposant exactement les mêmes outils (`github_publish`, `github_review_feedback`, `github_handoff`) à Grok.
- **Alternatives écartées** :
  - Dupliquer `publication.rs` dans `src/adapters/grok/` : violation du principe de maintenabilité et risque de divergence de sécurité.

## 5. Classification des diagnostics et quotas Grok

- **Décision** — Réutiliser la hiérarchie de priorité prouvée sur Antigravity (`Failure < Quota < Permission < Authentication`) appliquée aux lignes `stderr` et aux erreurs explicites du flux `stream-json` (`result.errors`, `result.error`, `error.message`, et refus dans `tool_call` `spawnError`/`readToolCall.result.error`/`function.result.error` uniquement pour `Permission`/`Authentication`).
- **Justification** — En mode headless, Grok 1.0.106 :
  - écrit `Error: Not signed in. Run \`grok login\` to authenticate...` sur `stderr` quand l’utilisateur n’est pas connecté ;
  - écrit `permission required: ... as a headless run cannot ask for approval` sur `stderr` tout en sortant avec le code `0` lorsqu’un outil exige une approbation ;
  - signale les quotas / limites d’usage (`usage limit`, `weekly limit`, `credit limit`, `spending limit`, `run out of credits`, `quota exhausted`, `quota exceeded`, `rate limit exceeded`) avec d’éventuelles échéances relatives (`resets in 1h2m3s`) ou absolues RFC 3339 (`resets at 2026-12-10T22:00:00Z`).
  - Les échecs ordinaires d’une commande shell exécutée par l’agent (`shellToolCall.result.failure`, par exemple un test unitaire qui échoue pendant le développement) ne doivent PAS être classés comme refus de permission ou échec de session.
- **Alternatives écartées** :
  - Traiter tout `tool_call` en échec comme un échec de tentative : provoquerait de faux négatifs dès qu’un test ou une commande exploratoire renvoie un code non nul avant correction par l’agent.
