# Contrat documentaire — `README.md` (GH-36)

Ce contrat définit les sections, exemples, règles de périmètre et renvois que `README.md` doit exposer pour satisfaire GH-36 et [Symphony §10.5 et §15.5](../../../SPEC.md).

## 1. Section `### Permissions headless Antigravity` (sous `## Utiliser Google Antigravity CLI`)

1. **Exemple `settings.json` et `/permissions`** :
   - Bloc JSON valide pour `~/.gemini/antigravity-cli/settings.json` contenant `permissions.allow` (et mention explicite de la gestion interactive via `/permissions` dans `agy`).
   - Règle `command(regex:...)` pour `meloetta agent-tool` compatible avec le chemin absolu quoté (`'...'`), couvrant le chemin Nix (`bin/.meloetta-wrapped` ou `bin/meloetta`), le socket `'/tmp/mlt-.../rpc'` et uniquement `(github_publish|github_review_feedback|github_handoff)`.
   - Indication claire de l’adaptation du chemin du binaire pour un binaire statique/local, du répertoire temporaire (`TMPDIR`) et du retrait de `github_review_feedback|github_handoff` lorsque `github_publish.review` est inactif.
   - Explication explicite du pourquoi une règle sur `meloetta` seul ou `.*meloetta agent-tool` (sans apostrophes autour du chemin) ne matche pas.
2. **Périmètre accordé et hors périmètre (§10.5 et §15.5)** :
   - Énumération concise de ce que la règle autorise et de ce qui reste hors périmètre (autre sous-commande `meloetta`, autre socket, autre outil, autre binaire hors chemin de déploiement, substitution shell non quotée), soumis à la politique effective (`deny > ask > allow`).
3. **Modes, `toolPermission`, sandbox Linux et diagnostic** :
   - Interaction entre `antigravity.mode` (GH-67, transmis via `--mode`), `agentMode`, `toolPermission` (`request-review`, `proceed-in-sandbox`, `strict`, `always-proceed`).
   - Sélection headless depuis `agy` v1.5.7 (`auto` si disponible, sinon `default`) et comportement d’`accept-edits` (approuve les éditions dans le workspace, applique la politique effective aux commandes shell).
   - Effet de l’indisponibilité du sandbox Linux (user namespaces non privilégiés absents ou bloqués).
   - Ordre de priorité `deny > ask > allow`.
   - Diagnostic d’un refus headless : avis `stderr` (« soft-denied ») pouvant se terminer avec un code de sortie `0` et classé en `antigravity_permission_denied` par Meloetta.
   - Liens vers [les permissions de la CLI](https://antigravity.google/docs/agent-permissions/#execution-modes-and-the-terminal-sandbox) et [le comportement headless](https://antigravity.google/docs/cli/headless/#permissions-in-headless-mode).
4. **Sous-commandes projet, wrappers et préfixes d’environnement** :
   - Exemples d’autorisations ciblées pour les commandes réellement nécessaires au projet (`git`, `cargo`, etc.) plutôt qu’un joker global.
   - Note sur les wrappers ou hooks réécrivant une commande (comme `rtk`) et les préfixes d’environnement (`VAR=val ...`) pouvant modifier la forme évaluée par la CLI.

## 2. Rappel dans `## Reprendre un ticket après épuisement d’un quota`

- Rappeler explicitement que lorsque `antigravity` figure dans `agent.fallback` (ex. `fallback: [antigravity]`), les [permissions headless Antigravity](#permissions-headless-antigravity) doivent être configurées avant la bascule pour éviter un blocage immédiat en `antigravity_permission_denied` dès la reprise.

## 3. Section `### Dépannage des statuts courants` (sous `## Consulter le tableau de bord local`)

Couvrir les quatre statuts avec cause, diagnostic et action attendue :

1. `antigravity_permission_denied` (« Action refusée par Antigravity ») — refus d’approbation en mode headless ; vérifier le diagnostic `stderr`, les règles explicites (`settings.json` / `/permissions`), le mode et `toolPermission`, retirer `github_publish.blocked.label` s’il est posé, puis relancer depuis **Détails** ou `POST /api/v1/{issue_identifier}/retry`.
2. `agent_quota_wait` (« En attente de la disponibilité d’un agent ») — tous les agents configurés dans `agent.kind` / `agent.fallback` sont en cooldown ; vérifier `agent.fallback` et les logs `agent_suspended`.
3. `issue_refresh_failed` (« Lecture du ticket impossible ») — échec de l’appel API GitHub (réseau, token ou rate limit) ; vérifier le champ `reason` dans les logs `refresh_failed`.
4. `max_failures_reached` (« Plafond d’échecs consécutifs atteint ») — plafond `agent.max_consecutive_failures` atteint ; corriger la cause, retirer le label de blocage éventuel, puis relancer via le tableau de bord (**Détails**) ou `POST /api/v1/{issue_identifier}/retry`.
