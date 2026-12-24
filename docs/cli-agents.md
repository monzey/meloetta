# Agents pris en charge

## Régler le niveau de raisonnement

Dans l’en-tête de `WORKFLOW.md`, chaque agent peut avoir son propre réglage,
y compris lorsqu’il prend le relais après épuisement d’un quota.

```yaml
grok:
  reasoning_effort: low
claude:
  reasoning_effort: medium
codex:
  reasoning_effort: high
```

Grok reçoit `--reasoning-effort low` et Claude Code reçoit `--effort medium`.
Pour [Codex](security.md), la valeur est transmise à chaque tour.
Antigravity ne propose pas ce réglage dans Meloetta.

Utilise une chaîne non vide sur une seule ligne. Meloetta retire les espaces
périphériques et laisse à chaque agent le contrôle des niveaux compatibles
avec sa version et son modèle. Omettre le champ ou écrire `null` conserve
le défaut de l’agent sans ajouter d’argument. Un changement valide s’applique
aux prochaines tentatives. Une erreur de type ou de format conserve la dernière
configuration valide et suspend les nouveaux départs jusqu’à correction.

## Utiliser Google Antigravity CLI

Installe `agy` et authentifie-le une première fois en mode interactif avec le
compte qui lance Meloetta. Dans l’en-tête du workflow, sélectionne l’agent.

```yaml
agent:
  kind: antigravity
antigravity:
  executable: agy
  turn_timeout_ms: 3600000
  stall_timeout_ms: 300000
  # mode: auto
  # model: gemini-3.1-pro-high
```

`agent.kind` accepte `codex`, `antigravity`, `grok` et `claude`. Sa valeur par défaut est
`codex`. L’exécutable Antigravity accepte un nom sur le `PATH` ou un chemin
absolu. Les valeurs non commentées sont les défauts. Le délai d’inactivité peut
être désactivé avec une valeur négative ou nulle. Un rechargement valide applique
le choix du moteur, du mode et du modèle aux futures tentatives.

- `antigravity.mode` accepte `accept-edits` et `auto`. La valeur explicite est
  transmise via `--mode` et prime sur le réglage local `agentMode`. Si le champ
  est omis, la CLI choisit le mode selon ses réglages et ses valeurs par défaut,
  ce qui permet notamment d’utiliser le mode local `default`.
  [Permissions en mode headless](https://antigravity.google/docs/cli/headless/#permissions-in-headless-mode)
- `auto` exige le sandbox terminal et un compte éligible. Il est disponible à
  partir d’Antigravity CLI 1.3.5 sur Linux et macOS et de la version 1.4.4 sur
  Windows. Les comptes Gemini Enterprise en sont exclus. Si `auto` est
  indisponible, la CLI utilise le mode `default`.
  [Modes d’exécution](https://antigravity.google/docs/cli/modes/)
- `antigravity.model` accepte une chaîne non vide, transmise via `--model`.
  Si le champ est omis, la CLI choisit le modèle. Utilise `agy models` pour
  lister les modèles disponibles.
  [Options de la CLI](https://antigravity.google/docs/cli/reference/#command-line-flags)

Antigravity traite un prompt rendu par tentative dans le répertoire du ticket.
Le tableau de bord affiche l’activité, les motifs d’échec, la durée de la
tentative et les compteurs de tokens transmis par Antigravity.

Sans configuration de publication, l’événement `local_handoff` indique le chemin
de la copie remise. La copie
reste disponible après redémarrage du service tant que le ticket reste ouvert.
Pour réarmer cette copie, tu peux utiliser le bouton **Relancer** dans le
panneau **Détails** du tableau de bord local (qui retire automatiquement le
marqueur sans redémarrer Meloetta) ou retirer manuellement le fichier
`.git/meloetta-local-handoff` à l’intérieur de celle-ci. Le ticket doit encore
remplir les conditions de routage. La tentative suivante ouvre une nouvelle
conversation et retrouve les fichiers de la copie. Si tu veux réarmer tout en
changeant le prompt, modifie le workflow puis déclenche la relance depuis le
tableau de bord (ou arrête Meloetta, modifie le workflow, retire le marqueur,
puis redémarre avec la même racine). Après un échec définitif, corrige sa cause
puis relance le ticket depuis le tableau de bord local ou via son endpoint HTTP
sans redémarrer le service.

La [recette sur un ticket de test](../specs/012-antigravity-cli/quickstart.md)
décrit la validation avec une installation authentifiée.

### Permissions headless Antigravity

En mode headless, `agy` ne peut pas afficher de demande d’approbation
interactive. Configure les autorisations dans
`~/.gemini/antigravity-cli/settings.json` (ou de façon interactive avec
`/permissions` dans une session `agy`) avant de lancer Meloetta avec
Antigravity.

```json
{
  "agentMode": "accept-edits",
  "toolPermission": "request-review",
  "permissions": {
    "allow": [
      "command(regex:'/nix/store/[a-z0-9]{32}-meloetta[^'/]*/bin/(\\.meloetta-wrapped|meloetta)' agent-tool '/tmp/mlt-[A-Za-z0-9]+/rpc' (github_publish|github_review_feedback|github_handoff))",
      "command(git status)",
      "command(git diff)",
      "command(git add)",
      "command(git commit)",
      "command(cargo test)"
    ]
  }
}
```

- **Règle du pont `meloetta agent-tool`** : Meloetta invoque le pont de
  publication avec le chemin absolu **quoté** du binaire courant et celui du
  socket Unix temporaire (`'<chemin_meloetta>' agent-tool '<socket>' <outil> '<JSON>'`).
  Sous Nix, ce chemin change à chaque build (et pointe vers
  `bin/.meloetta-wrapped` avec le wrapper de `package.nix`, ou `bin/meloetta`
  sans wrapper). Comme `command(regex:...)` évalue chaque jeton séparé par un
  espace comme une expression régulière ancrée (`^(?:motif)$`), une règle basée
  uniquement sur `meloetta` ou sur `.*meloetta agent-tool` (sans tenir compte
  des apostrophes autour du chemin) ne matche pas. Pour un binaire installé à un
  chemin fixe, remplace le premier jeton par ce chemin absolu quoté (par exemple
  `'/home/<utilisateur>/\\.local/bin/meloetta'` dans `settings.json`). Si `TMPDIR` ne pointe pas
  vers `/tmp`, adapte le préfixe du socket. Sans `github_publish.review`,
  restreins le quatrième jeton à `github_publish`.
- **Périmètre accordé et hors périmètre** ([Symphony §10.5](../SPEC.md#105-approval-tool-calls-and-user-input-policy) ·
  [§15.5](../SPEC.md#155-harness-hardening-guidance)) : cette règle n’autorise que
  l’appel du binaire `meloetta` du déploiement à la sous-commande `agent-tool`,
  sur un socket `/tmp/mlt-.../rpc`, pour les opérations nécessaires du pont
  (`github_publish`, `github_review_feedback`, `github_handoff`). Toute
  opération hors de ce périmètre — une autre sous-commande de `meloetta`, un
  autre socket Unix, un outil non listé, un binaire nommé `meloetta` hors du
  chemin de déploiement (ex. `./meloetta` ou `/tmp/meloetta`), ou une commande
  utilisant des substitutions shell non quotées (`$(...)`, backticks, `<(...)`,
  qui désactivent la correspondance par préfixe) — reste soumise à la politique
  effective et n’est pas auto-approuvée.
- **Modes, `toolPermission`, sandbox Linux et priorité** : Antigravity évalue
  les règles explicites dans l’ordre strict **`deny > ask > allow`** (une règle
  `deny` ou `ask`, par exemple `command(*)` dans `ask`, prime toujours sur
  `allow`). Pour les actions non couvertes par une règle explicite,
  `antigravity.mode` dans `WORKFLOW.md` (`accept-edits` ou `auto`, transmis via
  `--mode`) prime sur `agentMode` dans `settings.json`. Depuis `agy` v1.5.7,
  sans mode configuré, la CLI headless choisit `auto` lorsqu’il est disponible
  et `default` sinon. Le mode `accept-edits` approuve les créations et
  modifications de fichiers dans le workspace tout en appliquant la politique
  effective (`toolPermission` et règles explicites) aux commandes shell. Hors
  `auto`, `toolPermission` vaut `request-review` par défaut ;
  `proceed-in-sandbox` autorise les commandes confinées dans le sandbox et
  demande une approbation en dehors ; `strict` et `always-proceed` priment sur
  `auto`. Sur Linux, le sandbox terminal dépend des *user namespaces* non
  privilégiés du noyau : s’ils sont indisponibles ou bloqués, le sandbox est
  désactivé, `auto` n’est pas disponible (repli sur `default`) et
  `proceed-in-sandbox` se comporte comme `request-review`, ce qui rend les
  règles `permissions.allow` explicites indispensables. Voir
  [les permissions de la CLI](https://antigravity.google/docs/agent-permissions/#execution-modes-and-the-terminal-sandbox)
  et [le comportement headless](https://antigravity.google/docs/cli/headless/#permissions-in-headless-mode).
- **Diagnostic d’un refus headless** : lorsqu’une action exige une approbation
  indisponible en mode headless, `agy` peut la refuser (*soft-denied*), écrire
  un avis sur `stderr` (outil refusé et règle suggérée), poursuivre le tour et
  terminer avec un code de sortie `0`. Meloetta inspecte `stderr` et le flux
  JSON et classe tout refus reconnu en échec définitif
  `antigravity_permission_denied`.
- **Sous-commandes du projet, wrappers et préfixes d’environnement** : autorise
  uniquement les sous-commandes réellement nécessaires au workflow du dépôt
  (par exemple `command(git status)`, `command(git diff)`, `command(git add)`,
  `command(git commit)`, `command(cargo test)`, `command(cargo fmt)`, ou
  `command(regex:npm --prefix dashboard (ci|run build))`) plutôt qu’un joker
  global `command(*)`. Les wrappers ou hooks qui réécrivent une commande (comme
  `rtk`) ainsi que les préfixes d’environnement (`VAR=val ...`) peuvent modifier
  la forme effectivement évaluée par la CLI selon sa politique : vérifie la
  commande refusée dans `stderr` si une règle ne matche pas comme prévu.

## Utiliser Grok CLI

Installe la CLI **Grok Build (`grok`)** dans le `PATH` (ou configure son chemin
absolu), puis authentifie-la avec le compte qui lance Meloetta :

- en mode interactif avec `grok login` (ou `grok login --device-code` sans navigateur),
- ou via la variable d’environnement `XAI_API_KEY`.

Dans l’en-tête du workflow, sélectionne `grok` comme agent principal ou de secours :

```yaml
agent:
  kind: grok
  fallback: [antigravity, codex]
grok:
  executable: grok
  turn_timeout_ms: 3600000
  stall_timeout_ms: 300000
  # model: grok-4
  # permission_mode: dontAsk
  # sandbox: workspace
```

Les valeurs `executable`, `turn_timeout_ms` et `stall_timeout_ms` de l’exemple
sont les défauts ; un `stall_timeout_ms` inférieur ou égal à `0` désactive le
contrôle d’inactivité pour Grok. Les champs `model`, `permission_mode`
(`default`, `acceptEdits`, `auto`, `dontAsk`, `bypassPermissions`, `plan`) et
`sandbox` sont optionnels. L’exécutable est vérifié au démarrage et lors du
rechargement à chaud dès que `grok` figure dans `agent.kind` ou `agent.fallback`.

Meloetta lance `grok` directement sans shell dans son propre groupe de processus,
avec la mémoire inter-sessions désactivée (`--no-memory`), le flux structuré
`--output-format stream-json`, le répertoire de la copie (`--cwd`) et le prompt
transmis via un fichier temporaire `0600` hors de la copie (supprimé en fin de
tentative). Les variables d’authentification Grok (`HOME`, `GROK_HOME`,
`XAI_API_KEY`) sont conservées. Les fragments de réflexion du flux sont regroupés
en une seule ligne de chronologie, et le compte rendu de tour reprend le dernier
message de l’assistant plutôt que le texte brut du résultat.
[Chronologie du tableau de bord](dashboard.md)

Avec `github_publish` activé, autorise la commande
`meloetta agent-tool` pour permettre les opérations `github_publish`,
`github_review_feedback` et `github_handoff`. Sans `github_publish`, une fin
réussie applique la même remise locale persistante (`.git/meloetta-local-handoff`)
qu’Antigravity.

## Utiliser Claude Code CLI

Installe [Claude Code](https://code.claude.com/docs/en/setup) et rends `claude`
accessible dans le `PATH` du service. Sous le compte qui exécute Meloetta,
connecte-toi avec `claude auth login`, ou fournis `ANTHROPIC_API_KEY` ou un
`CLAUDE_CODE_OAUTH_TOKEN` généré avec `claude setup-token` dans l’environnement
du service. [Authentification Claude Code](https://code.claude.com/docs/en/authentication)

```yaml
agent:
  kind: claude
  fallback: [antigravity, grok]
claude:
  executable: claude
  turn_timeout_ms: 3600000
  stall_timeout_ms: 300000
  # model: claude-sonnet-4-6
  # permission_mode: dontAsk
```

Le bloc `claude` est optionnel. L’exécutable accepte un nom sur le `PATH` ou
un chemin absolu. Le délai absolu doit être positif. Un seuil d’inactivité
inférieur ou égal à zéro désactive ce contrôle. Meloetta valide la configuration
et l’exécutable au démarrage et à chaque rechargement dès que Claude est
sélectionné, y compris dans `agent.fallback`.

Avec `permission_mode` omis, Claude applique sa politique locale. Pour un
service sans interface, configure des autorisations ciblées pour les commandes
nécessaires. Avec `dontAsk`, Claude refuse les actions nécessitant une
approbation et applique les règles d’autorisation configurées. Le mode
`bypassPermissions` supprime les demandes d’approbation et doit être réservé
aux environnements isolés prévus à cet effet. Les autres modes acceptés sont
`default`, `manual`, `acceptEdits`, `plan` et `auto`, selon la version et la
politique Claude Code installées. [Modes de permission de la CLI](https://code.claude.com/docs/en/cli-reference#cli-flags)

Meloetta lance Claude dans la copie du ticket, transmet le prompt sur l’entrée
standard et lit le flux JSON pour le suivi d’activité et les métriques par
agent. Avec `github_publish` activé, autorise la commande `meloetta agent-tool` pour
la publication et, avec la revue activée, la lecture des retours et la remise
de la PR après validation de la CI. Sans `github_publish`, une tentative
réussie enregistre la remise locale dans `.git/meloetta-local-handoff`.

## Reprendre un ticket après épuisement d’un quota

Liste les agents de secours dans l’ordre souhaité. `kind` désigne le premier
choix et vaut `codex` par défaut. Sans `fallback`, le workflow utilise ce seul
agent.

```yaml
agent:
  kind: codex
  fallback: [antigravity, claude, grok]
```

Configure chaque agent listé. Quand un agent signale un quota épuisé,
Meloetta suspend ses nouvelles tentatives jusqu’à l’échéance annoncée. Sans
échéance exploitable, une tentative peut vérifier sa disponibilité après
10 secondes au plus, selon `agent.max_retry_backoff_ms`.

Le premier agent disponible poursuit dans la même copie avec les fichiers
modifiés et les commits. Si tous les agents compatibles sont suspendus,
le ticket attend la prochaine échéance. Le tableau de bord et les journaux
indiquent les agents concernés, le motif et l’échéance.

Avec la publication activée, chaque agent configuré peut reprendre la PR à
l’aide des outils du workflow, sous réserve de la politique headless
d’Antigravity, de Claude ou de Grok. En particulier, lorsque `antigravity`
figure dans `agent.fallback` (par exemple `fallback: [antigravity]`), configure
au préalable les [permissions headless Antigravity](#permissions-headless-antigravity)
(règle `meloetta agent-tool` et commandes du projet) afin d’éviter un blocage
immédiat en `antigravity_permission_denied` dès le basculement. La CI exigée
s’applique au SHA publié avant la remise en revue.
