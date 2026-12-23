<p align="center">
  <img src="https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon/other/official-artwork/648.png" width="96" alt="Meloetta" />
</p>

<h1 align="center">Meloetta</h1>

<p align="center">
  Orchestrateur en <strong>Rust</strong> qui pilote des sessions d’agents IA depuis <strong>GitHub Issues</strong> et <strong>GitHub Projects v2</strong>, avec un workspace Git isolé par ticket et un packaging <strong>Nix</strong>.
</p>

<p align="center">
  <a href="https://github.com/monzey/meloetta/actions/workflows/nix.yml"><img src="https://github.com/monzey/meloetta/actions/workflows/nix.yml/badge.svg?branch=main" alt="CI" /></a>
  <a href="https://github.com/monzey/meloetta/releases"><img src="https://img.shields.io/github/v/release/monzey/meloetta" alt="Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Licence Apache-2.0" /></a>
</p>

---

## En bref

Meloetta surveille vos dépôts GitHub, prépare automatiquement une copie de travail dédiée par ticket et orchestre l’exécution d’agents de code en parallèle selon une [concurrence configurable](#concurrence) (`codex` par défaut).

- **Pilotage GitHub natif** — Routing par labels GitHub Issues ou colonnes Kanban [GitHub Projects v2](#utiliser-github-projects-v2-comme-tracker), gestion des [dépendances d’issues](#dépendances-dissues-github) et support [multi-workflows](#charger-plusieurs-workflows).
- **Multi-agents** — Compatible avec **Codex** (par défaut), [**Claude Code CLI**](#utiliser-claude-code-cli), [**Google Antigravity CLI**](#utiliser-google-antigravity-cli) et [**Grok CLI**](#utiliser-grok-cli).
- **Résilient en continu** — Workspaces isolés avec [hooks de cycle de vie](#configurer-les-hooks-du-cycle-de-vie-des-workspaces), [reprise après quota](#reprendre-un-ticket-après-épuisement-dun-quota) ou [redémarrage](#reprendre-après-un-redémarrage), plafond d’échecs et [arrêt progressif](#arrêt-progressif-avant-maintenance).
- **Images des tickets** — Les captures PNG, JPEG, WebP et SVG collées dans l’issue ou une revue sont téléchargées dans la copie, ignorées par Git, et exposées aux agents. Codex reçoit en plus les images matricielles au premier tour.
- **Observabilité & distribution** — [Tableau de bord local](#consulter-le-tableau-de-bord-local), notifications asynchrones, binaire statique Linux (`x86_64` / `aarch64`) et flake **NixOS / Home Manager**.

### Navigation rapide

[Installation Nix](#installer-avec-nixos-ou-home-manager) · [Binaire statique](#installer-le-binaire) · [Lancer le service](#lancer-le-service) · [Sécurité](#posture-de-confiance-et-de-sécurité) · [Tableau de bord](#consulter-le-tableau-de-bord-local) · [Licence](#licence)

## Installer avec NixOS ou Home Manager

Le flake fournit un paquet pour `x86_64-linux` et `aarch64-linux`.
Ajoute Meloetta aux entrées de ton flake.

```nix
inputs.meloetta.url = "github:monzey/meloetta";
```

Dans un module qui reçoit `pkgs` et a accès à `inputs`, ajoute le paquet à
`environment.systemPackages` pour NixOS.

```nix
environment.systemPackages = [
  inputs.meloetta.packages.${pkgs.stdenv.hostPlatform.system}.default
];
```

Pour Home Manager, utilise la même liste dans `home.packages`. Sans flakes,
utilise `pkgs.callPackage /chemin/vers/meloetta/package.nix { }` dans ta liste
de paquets, avec une version de Nixpkgs capable de compiler les dépendances
Rust du projet.

Si ton module attend `inputs` en argument, transmets-le via
`specialArgs` pour NixOS ou `extraSpecialArgs` pour Home Manager
(`home-manager.extraSpecialArgs` si Home Manager est intégré à NixOS).

Après avoir appliqué ta configuration, vérifie l’installation avec
`meloetta --version` (ou `meloetta -V`). Le paquet fournit Git et Bash à Meloetta.
Pour un workflow Codex, installe Codex séparément, rends-le accessible dans le `PATH`,
puis authentifie-le avec `codex login`. Meloetta utilise `codex app-server`.

Depuis un clone de Meloetta, `nix build` permet aussi de vérifier le
paquet localement avec `./result/bin/meloetta --version`.

## Installer le binaire

Sur le serveur Linux, identifie l’architecture avec `uname -m`.

| Résultat | Archive |
| --- | --- |
| `x86_64` | `meloetta-vX.Y.Z-linux-x86_64-musl.tar.gz` |
| `aarch64` (ARM64) | `meloetta-vX.Y.Z-linux-aarch64-musl.tar.gz` |

Télécharge l’archive correspondante et son fichier `.sha256` depuis la même
[GitHub Release](https://github.com/monzey/meloetta/releases). Dans le dossier de
téléchargement sur le serveur, remplace `vX.Y.Z` par le tag choisi et lance les
commandes suivantes.

```sh
archive="meloetta-vX.Y.Z-linux-$(uname -m)-musl.tar.gz"
sha256sum -c "$archive.sha256" &&
  tar -xzf "$archive" meloetta &&
  install -Dm755 meloetta "$HOME/.local/bin/meloetta" &&
  "$HOME/.local/bin/meloetta" --version
```

Pour le tag `vX.Y.Z`, le binaire affiche `meloetta X.Y.Z`, même sans
`WORKFLOW.md` ni jeton.

Le binaire statique fonctionne sans Nix, Rust ni Node.js. Installe `git`,
`bash` et l’agent sélectionné, rends-les accessibles dans le `PATH` et
authentifie l’agent.

## Lancer le service

1. Prépare un clone local du dépôt à traiter et configure
   [WORKFLOW.md](WORKFLOW.md). Renseigne le dépôt GitHub, l’étiquette de routage
   et une racine d’espaces de travail située hors du dépôt source.
2. Charge un jeton GitHub limité à la lecture des Issues du dépôt dans
   `MELOETTA_GITHUB_TOKEN`. Applique l’étiquette de routage aux tickets voulus.
3. Depuis la racine du clone, lance `meloetta` pour charger `./WORKFLOW.md`.
   Pour choisir un autre fichier, utilise `meloetta /chemin/vers/WORKFLOW.md`
   ou `meloetta --workflow /chemin/vers/WORKFLOW.md`.
   Tu peux placer `--port 8080` avant ou après le choix du fichier, par exemple
   `meloetta config/WORKFLOW.md --port 8080`.

Dans le workflow, une racine d’espaces de travail relative est résolue depuis
le dossier du fichier sélectionné. Une source relative est résolue depuis le
répertoire courant. Les deux chemins acceptent `~` en tête et les références
d’environnement `$VAR`.

Le [profil de l’adaptateur GitHub](docs/github-adapter-profile.md) décrit le
routage, les lectures et quotas, les diagnostics et les outils natifs. Pour
piloter Meloetta depuis un tableau Kanban GitHub Projects v2 (états `Status`,
priorités `1..4`, remise en revue et blocage par colonne), consulte le
[profil de l’adaptateur GitHub Projects](docs/github-project-adapter-profile.md).

### Utiliser GitHub Projects v2 comme tracker

Déclare `tracker.kind: github_project` dans `WORKFLOW.md` pour filtrer les
issues d’un dépôt cible depuis un tableau GitHub Projects v2 (utilisateur ou
organisation) :

```yaml
tracker:
  kind: github_project
  provider:
    owner: monzey
    project_number: 3
    repository: monzey/rotom
    token: $MELOETTA_GITHUB_TOKEN
    status_field: Status
    priority_field: Priority
  active_states: [Todo, In Progress]
  terminal_states: [Done, Cancelled]
  required_labels: []

github_publish:
  base: main
  branches:
    sources: [feature/, hotfix/]
    targets: [main]
  review:
    status: In Review
    workflow: ci.yml
  blocked:
    status: Blocked
    comment: true
```

Pour limiter un workflow `github` ou `github_project` à une personne, ajoute
`assignee: monzey` dans `tracker.provider`. Omettre la clé désactive ce filtre.
La valeur doit être une chaîne littérale non vide de lettres et chiffres ASCII
ou de tirets, sans `@` ni `$VAR`. Les espaces aux extrémités sont retirés et la
casse est ignorée. Mets les logins numériques entre guillemets.

Une seule correspondance parmi les personnes assignées suffit. Les tickets sans
affectation ou confiés uniquement à d’autres personnes restent visibles mais ne
sont pas lancés. Le dépôt, l’état, les labels et les dépendances restent contrôlés.
Au prochain rafraîchissement, le retrait de cette personne arrête le travail ou
empêche sa reprise. Son retour permet une nouvelle sélection.

Plusieurs workflows peuvent partager un même tableau GitHub Projects central en
filtrant chacun leur dépôt cible (`tracker.provider.repository`), et coexister
dans la même instance avec des workflows `tracker.kind: github`. Les détails de
permissions (`Projects: Read` / `Projects: Read and write`), de mapping de
priorité et de diagnostics figurent dans
[docs/github-project-adapter-profile.md](docs/github-project-adapter-profile.md).

### Charger plusieurs workflows

Répète `--workflow` pour faire tourner plusieurs projets dans la même instance.

```sh
meloetta --workflow rotom/WORKFLOW.md --workflow bonsly/WORKFLOW.md \
  --max-concurrent-agents 2 --port 8080
```

| Fichier | `tracker.provider.repository` | `tracker.required_labels` | `github_publish.repository` |
| --- | --- | --- | --- |
| `rotom/WORKFLOW.md` | `monzey/arceus` | `[meloetta, "repo:rotom"]` | `monzey/rotom` |
| `bonsly/WORKFLOW.md` | `monzey/arceus` | `[meloetta, "repo:bonsly"]` | `monzey/bonsly` |

Donne à chaque workflow son clone local `workspace.source` et une racine
`workspace.root` distincte des autres racines et extérieure aux clones sources.
Chaque fichier fournit ses propres instructions, hooks et paramètres d’agent.
Pour surveiller des trackers distincts, renseigne les dépôts voulus dans
`tracker.provider.repository`. Deux issues `GH-42` provenant de dépôts
différents peuvent alors être traitées en parallèle.

Le jeton de chaque tracker doit pouvoir lire les issues et leurs dépendances
dans son dépôt. Si tu actives la publication ou la remise en revue, configure
aussi les droits d’écriture dans les dépôts concernés, comme décrit dans la
[configuration GitHub](#passer-un-ticket-en-revue). Les variables de jeton du
tracker et d’accès ntfy déclarées dans les workflows sont retirées de
l’environnement des agents et des hooks.

Quand l’état et les labels d’un ticket correspondent à plusieurs workflows du
même tracker, Meloetta journalise `workflow_routing_ambiguous` avec le dépôt,
le ticket et les chemins des workflows concernés. Il attend une correspondance
unique avant le lancement ou la relance. Une tentative devenue ambiguë
s’interrompt lorsque la réconciliation détecte le changement. Si le workflow
d’origine reste le seul éligible après correction, il reprend sa propre copie.

Pour retrouver une tentative après redémarrage, recharge le même fichier avec
sa racine et son tracker. L’ordre des options `--workflow` peut changer. En mode
multi-workflows, redémarre pour changer de tracker, déplacer un clone ou une
racine, ou introduire un nouveau nom de variable d’accès. Les changements
d’instructions, de labels et de hooks sont rechargés séparément par workflow.
La racine HTTP affiche les liens vers les vues de chaque workflow. Les API
de ces vues sont sous `/workflows/<rang>/api/v1/`, dans l’ordre des options.
Si les ports YAML diffèrent, `--port` désigne le port commun.

### Arrêt progressif avant maintenance

Envoie `SIGUSR1` au processus Meloetta pour demander un arrêt progressif, par
exemple avec `kill -USR1 "$pid"` en remplaçant `$pid` par son PID. Si le
tableau de bord est activé, tu peux aussi envoyer une requête locale
`curl -X POST http://127.0.0.1:8080/api/v1/drain` en adaptant le port.
La réponse HTTP `202` contient `draining: true` et le nombre de tentatives
encore actives dans `active_attempts`.
En mode multi-workflows, envoie la requête sur l’API de l’un des workflows.
Elle déclenche le drainage de toute l’instance et le compteur de sa réponse
concerne le workflow interrogé.

Meloetta suspend les nouveaux lancements et les relances. Les agents terminent
leur tour en cours. Les contrôles d’inactivité et d’éligibilité des tickets
continuent à s’appliquer. Quand la dernière tentative se termine, Meloetta
sauvegarde l’état de reprise et d’observabilité puis quitte avec le code `0`.
Les relances en attente et les suivis de CI reprennent au prochain démarrage.

Les journaux signalent la demande et la fin avec `drain_requested` et
`drain_completed`. Le champ `draining` est également disponible dans l’état
HTTP et le flux SSE. Une demande répétée laisse le drain en cours se poursuivre.
`SIGTERM` et `SIGINT` déclenchent toujours l’arrêt immédiat et la sauvegarde
des tentatives interrompues, y compris pendant le drain.

### Dépendances d’issues GitHub

Meloetta lit les dépendances natives « bloquée par » des issues actives qui
portent tous les labels de `tracker.required_labels`. Une issue attend tant
qu’un bloqueur est actif. Dès que tous les bloqueurs sont terminaux, le prochain
cycle de lecture réussi rend l’issue éligible. GitHub utilise l’état terminal
`closed`, comparé sans tenir compte de la casse. Un nouveau bloqueur actif
déclenche la réconciliation habituelle d’une tentative en cours, avec
conservation de sa copie de travail. [API des dépendances GitHub](https://docs.github.com/en/rest/issues/issue-dependencies)

Les lectures suivent la pagination et les délais de quota du client GitHub
avec le jeton de lecture. En cas d’erreur réseau, de quota ou de réponse
incomplète, le cycle de sélection est ignoré. Un `404` sur les dépendances
reste une erreur, car il peut indiquer une ressource inaccessible. Un `501`
sur la première page, en l’absence de signal de quota, indique que l’instance
ne fournit pas cette fonctionnalité et conserve le routage historique pour
cette lecture. Un `501` sur une page suivante invalide la lecture.

Le prompt Liquid peut itérer sur `issue.blocked_by`. Chaque entrée expose
`id`, `identifier` et `state`, y compris quand son bloqueur est fermé.
L’identifiant prend la forme `GH-N` dans le dépôt configuré ou
`owner/repo#N` pour un bloqueur d’un autre dépôt. L’ID d’issue GitHub
reste stable entre les lectures.

### Concurrence

`agent.max_concurrent_agents` fixe le plafond des tentatives simultanées de
chaque workflow.
Il accepte un entier strictement positif et vaut 10 par défaut. Le workflow du
dépôt fixe ce plafond à 2. `agent.max_concurrent_agents_by_state` permet de
fixer un plafond par état, par exemple `{open: 2}` pour les tickets GitHub
ouverts. Les clés ignorent la casse et les espaces aux extrémités. Les entrées
invalides sont ignorées et la plus petite valeur valide départage les clés
équivalentes. Un état sans plafond propre utilise le plafond du workflow.

Avec plusieurs workflows, `--max-concurrent-agents` fixe en plus le plafond
commun de l’instance. Par défaut, Meloetta retient le plus petit des plafonds
de workflow au démarrage. En mode mono-workflow, le plafond du workflow
s’applique et l’option CLI peut aussi fixer une borne pour l’instance.
Les premiers lancements et les relances doivent disposer d’un créneau à
chaque plafond applicable. Meloetta compte les tentatives selon leur dernier état réconcilié,
jusqu’à leur fin effective. Une baisse de plafond peut retarder les admissions
pendant que les tentatives en cours se poursuivent.

`agent.max_turns` fixe le nombre maximal de tours Codex par tentative. Il accepte
un entier strictement positif et vaut 20 par défaut. Le workflow du dépôt fixe
explicitement cette limite à 1. Après chaque tour réussi, Meloetta relit le ticket.
Tant que le ticket reste actif et routable et que le plafond le permet, le tour
suivant se déroule dans le même processus et le même thread Codex.

Les journaux JSON `session_metrics` indiquent le cumul global des tokens et de la
durée, ainsi que la dernière limite de débit reçue. Ils identifient l’agent avec
`agent_kind` et sont émis à la fin de chaque tentative. Le
[contrat des journaux](specs/009-codex-session-metrics/contracts/session-metrics.md)
décrit les valeurs et leur unité.

### Plafond d’échecs consécutifs

Pour éviter qu’un ticket coincé dans une boucle d’échecs récurrents ne consomme
indéfiniment des relances et des quotas, tu peux définir le champ optionnel
`agent.max_consecutive_failures` dans `WORKFLOW.md` :

```yaml
agent:
  max_consecutive_failures: 5   # optionnel : entier >= 1 (illimité si absent)
```

Lorsque ce champ est absent (ou `null`), Meloetta conserve son comportement
historique sans plafond. Toute valeur entière strictement positive (`>= 1`) est
validée au démarrage et appliquée à chaud lors d’un rechargement de
`WORKFLOW.md` :

- le compteur par ticket s’incrémente sur chaque échec transitoire d’exécution
  (y compris tentative bloquée ou échec de hook/synchronisation) ainsi que sur
  chaque échec de la CI suivie (`ci_failed`) ;
- les événements qui ne sont pas des échecs du ticket **ne sont pas comptés** :
  suspensions ou attentes de quota (`agent_quota_exhausted`,
  `agent_quota_wait`), créneaux occupés (`slot_unavailable`), attente normale de
  CI (`ci_waiting`), indisponibilité temporaire de lecture CI/tracker
  (`ci_check_unavailable`, `issue_refresh_failed` avant lancement), continuations
  propres (`continuation`), bascules de publication (`publication_agent_required`),
  conflits de fusion (`pr_merge_conflict`) et interruptions liées à un arrêt du
  service (`attempt_interrupted`) ;
- le compteur repart à zéro dès qu’une tentative aboutit à une PR prête pour
  revue (`review_ready`) ou à une remise locale réussie (`local_handoff`), lors
  d’une nouvelle demande de révision humaine ou d’une relance manuelle ;
- le compteur est persisté dans `.meloetta-recovery-*.json` afin d’être conservé
  à travers un redémarrage pendant une attente de relance ;
- lorsque le plafond est atteint, le ticket bascule en échec définitif avec le
  motif `max_failures_reached` (« Plafond d’échecs consécutifs atteint » dans
  le tableau de bord local et dans les commentaires de blocage GitHub si
  `github_publish.blocked` est activé) et cesse d’être relancé.

## Configurer les hooks du cycle de vie des workspaces

La section optionnelle `hooks` de `WORKFLOW.md` permet d’exécuter des scripts
shell dans le répertoire de la copie de travail du ticket :

```yaml
hooks:
  after_create: |
    # Exécuté une seule fois à la création de la copie (bloquant)
  before_run: |
    # Exécuté avant chaque tentative d’agent (bloquant)
  after_run: |
    # Exécuté après chaque tentative d’agent (journalisé et ignoré en cas d’échec)
  before_remove: |
    # Exécuté avant la suppression d’une copie terminale (journalisé et ignoré)
  timeout_ms: 60000
```

`hooks.timeout_ms` vaut `60000` ms (60 s) par défaut et doit être strictement
positif. Un dépassement de délai arrête le groupe de processus du hook et
journalise l’échec avec une sortie tronquée. Les
modifications valides de `hooks` dans `WORKFLOW.md` s’appliquent à chaud aux
exécutions suivantes.

## Posture de confiance et de sécurité

Meloetta est conçu pour un service headless dans un environnement administré
par un opérateur de confiance. Le workflow et ses hooks shell s’exécutent sous
le compte du service et doivent être maîtrisés. Le contenu des tickets, des
revues et des dépôts peut provenir de tiers. Les limites d’accès dépendent du
sandbox effectif de l’agent et des permissions du compte ou de son environnement
d’exécution. [Symphony §10.5](SPEC.md#105-approval-tool-calls-and-user-input-policy) ·
[Symphony §15](SPEC.md#15-security-and-operational-safety)

### Espaces de travail et secrets

Chaque agent et chaque hook démarrent dans la copie dédiée au ticket sous
`workspace.root`. Meloetta valide les chemins, refuse les liens symboliques dans
le chemin de travail et impose une racine hors du dépôt source, non modifiable
par le groupe ou les autres utilisateurs. Les hooks s’exécutent via `bash`
avec les droits du compte du service.

Renseigne `tracker.provider.token` par une référence `$VAR`. Le service résout
cette variable et conserve le jeton de lecture ainsi que
`MELOETTA_GITHUB_PUBLISH_TOKEN` et les variables `$VAR` déclarées dans
`notifications` côté hôte. Les quatre agents reçoivent un
environnement filtré dont ces variables sensibles sont explicitement exclues.
Les hooks héritent de l’environnement du service avec
ces variables de jetons et de notification retirées. Garde les jetons hors du dépôt, des
fichiers lus au démarrage des shells et des magasins d’identifiants
accessibles aux agents. Les outils GitHub utilisent le jeton côté hôte dans
le [périmètre du ticket](docs/github-adapter-profile.md#outils-natifs).

### Images jointes

Lors de la préparation d’une tentative, Meloetta télécharge les images du corps
de l’issue (`github` et `github_project`) dans `.meloetta/attachments/`.
`github_review_feedback` fait de même pour les revues, commentaires et fils non
résolus, dans `.meloetta/review-attachments/`. Le dossier `.meloetta/` est ajouté
à `.git/info/exclude` : `git status` et `git add` ne le prennent pas. Les URL hors de la liste d’hôtes GitHub, les redirections vers un hôte non
autorisé, les fichiers de plus de 5 Mio et les formats autres que PNG, JPEG,
WebP ou SVG sain sont ignorés. Le jeton n’est pas envoyé vers une URL signée ni après une redirection.
Une image indisponible n’empêche pas la tentative. Le prompt peut citer
`issue.attachments`. Codex ajoute les fichiers PNG, JPEG et WebP disponibles en
`localImage` au premier tour ; les SVG restent des fichiers à ouvrir.

### Approbations, sandbox et demandes interactives

| Agent | Politique effective | Traitement headless |
| --- | --- | --- |
| Codex | Défauts durcis et surcharges détaillés ci-dessous. | Meloetta répond `decline` aux approbations de commande et de fichier, même avec une politique personnalisée. Les demandes d’entrée utilisateur telles que `item/tool/requestUserInput` reçoivent une erreur JSON-RPC `-32601`. Un appel d’outil dynamique indisponible reçoit un résultat d’échec. La suite du tour dépend de la réponse de l’app-server et des délais du service. |
| Antigravity | Le mode suit la configuration locale quand `antigravity.mode` est omis, avec une surcharge optionnelle (`accept-edits` ou `auto`) transmise via `--mode`. Les permissions et les contrôles d’isolation restent gérés par la CLI (`auto` exige le sandbox terminal et un compte éligible). [Permissions headless Antigravity](https://antigravity.google/docs/cli/headless/#permissions-in-headless-mode) | Meloetta fournit le prompt puis ferme l’entrée. La CLI peut refuser une action demandant une approbation tout en poursuivant le traitement. Un refus reconnu dans le flux ou les diagnostics bloque la tentative en `antigravity_permission_denied`, même avec un code de sortie nul. |
| Grok | La CLI applique sa configuration locale quand `grok.permission_mode` et `grok.sandbox` sont omis, avec prise en compte de `GROK_SANDBOX`. Une surcharge est transmise via `--permission-mode` ou `--sandbox`. Une valeur explicite pour `grok.sandbox` remplace aussi la variable d’environnement. [Mode headless Grok](https://github.com/xai-org/grok-build/blob/main/crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md) | L’entrée standard est fermée. Les actions qui exigent une approbation indisponible peuvent être refusées par la CLI. Meloetta traite les refus reconnus comme `grok_permission_denied`. |
| Claude Code | Le mode suit la configuration locale, avec une surcharge optionnelle `claude.permission_mode` transmise via `--permission-mode`. Le sandbox et les règles locales ou administrées restent gérés par la CLI. [Référence CLI Claude Code](https://code.claude.com/docs/en/cli-reference#cli-flags) | Meloetta lance `claude -p` et ferme l’entrée après le prompt. Avec `dontAsk`, la CLI applique les autorisations configurées et refuse les actions qui solliciteraient un accord. Meloetta traite les refus signalés, notamment `permission_denials` dans le résultat JSON, comme `claude_permission_denied`. |

Meloetta ne propose aucun canal opérateur pour répondre à une demande
interactive pendant une tentative. Pour les trois CLI, la configuration
locale détermine quelles actions peuvent avancer en mode headless. Une
tentative qui attend la CLI reste soumise à ses délais d’exécution et
d’inactivité configurés. Les refus identifiés des CLI sont définitifs pour
la tentative.

### Configuration Codex

Le bloc optionnel `codex` accepte les champs de Symphony (§5.3.6 et §6.4).
La commande par défaut est `codex app-server`. Les délais par défaut sont de
`5000` ms pour `read_timeout_ms`, `3600000` ms pour `turn_timeout_ms` et
`300000` ms pour `stall_timeout_ms`.

Le champ optionnel `codex.model` choisit le modèle à l’ouverture du fil
(`thread/start`) pour toute la session. Par exemple, ajoute `model: gpt-5.4`
sous `codex`. La valeur doit être une chaîne qui contient au moins un
caractère autre qu’un blanc. Si le champ est omis ou vaut `null`, Codex
résout son modèle par défaut à partir de sa configuration locale.

Les valeurs de sécurité ci-dessous s’appliquent séparément à chaque champ
omis ou `null`.

| Champ | Défaut et transmission |
| --- | --- |
| `codex.approval_policy` | `never` envoyé dans `approvalPolicy` sur `thread/start` et `turn/start`. Une surcharge est une chaîne ou un objet Codex non vide. |
| `codex.thread_sandbox` | `workspace-write` envoyé dans `sandbox` sur `thread/start`. Une surcharge est une chaîne non vide sur une ligne. |
| `codex.turn_sandbox_policy` | Objet `sandboxPolicy` sur `turn/start`, de type `workspaceWrite` avec `networkAccess: false`, `excludeSlashTmp: true` et `excludeTmpdirEnvVar: true`. Les racines inscriptibles incluent `<cwd>` et, avec `github_publish`, `<cwd>/.git` pour les commits locaux. Une surcharge est un objet portant un `type` non vide et transmis tel quel. Si `writableRoots` est présent, il doit être une liste de chaînes non vides. |

Meloetta valide le modèle et la forme des surcharges au chargement et au
rechargement. Une modification valide s’applique aux tentatives suivantes
sans redémarrage. Une édition invalide conserve la dernière configuration
active et suspend les nouveaux départs jusqu’à correction.
[Protocole Codex App Server](https://learn.chatgpt.com/docs/app-server)

### Durcissement en production

- Exécute le service sous un utilisateur OS dédié, limite les permissions
  de la racine des workspaces et applique une isolation OS, conteneur ou VM
  adaptée aux données traitées et aux accès réseau nécessaires.
- Utilise des jetons distincts, limités au dépôt et aux permissions requises
  pour la lecture et, si elle est activée, la publication ou la revue.
  Pour les CLI, autorise précisément les commandes nécessaires au workflow.
- Réserve les labels de `tracker.required_labels` aux issues dont le routage
  a été approuvé. Configure un
  [plafond d’échecs consécutifs](#plafond-déchecs-consécutifs) adapté à la
  charge du service et aux quotas des agents.

### Compatibilité Symphony et restrictions volontaires du profil Meloetta

- **Compatibilité ascendante (`SPEC.md` §5.3 & §5.3.1)** : les clés inconnues
  de premier niveau dans le front matter YAML de `WORKFLOW.md` (par exemple
  `worker` ou une future extension Symphony) sont ignorées. Les clés
  supplémentaires dans `tracker.provider` sont préservées par la couche de
  configuration cœur tout en conservant la validation stricte de `repository` et
  `token` (`$VAR`). En revanche, les sections gérées par Meloetta (`tracker`,
  `workspace`, `hooks`, `polling`, `agent`, `codex`, `antigravity`, `grok`, `claude`,
  `github_publish`, `notifications`, `server`) rejettent explicitement les clés inconnues et les
  valeurs invalides ou mal typées.
- **Choix d’implémentation et durcissements conservés (`SPEC.md` §5.2, §5.3.1, §5.3.3, §15.5)** :
  - le front matter YAML délimité par `---` est obligatoire (pas de démarrage sur
    une configuration vide) ;
  - `tracker.required_labels` doit être non vide : mesure de durcissement
    (`SPEC.md` §15.5) empêchant le traitement automatique de toutes les issues
    ouvertes d’un dépôt GitHub sans étiquette de routage explicite ;
  - `workspace.root` est obligatoire (sans défaut implicite
    `<tmp>/symphony_workspaces`) afin d’imposer le choix explicite d’une racine
    isolée hors du dépôt source ;
  - `workspace.source` est obligatoire : profil Git de Meloetta qui clone le
    dépôt source local dans chaque copie de ticket sans modifier le clone
    d’origine.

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

La [recette sur un ticket de test](specs/012-antigravity-cli/quickstart.md)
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
- **Périmètre accordé et hors périmètre** ([Symphony §10.5](SPEC.md#105-approval-tool-calls-and-user-input-policy) ·
  [§15.5](SPEC.md#155-harness-hardening-guidance)) : cette règle n’autorise que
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
`XAI_API_KEY`) sont conservées.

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

## Reprendre après un redémarrage

Meloetta conserve les relances, les tentatives interrompues, le suivi de CI et
les suspensions de quota dans un fichier privé `.meloetta-recovery-*.json`
sous `workspace.root`. Pour retrouver cet état, redémarre avec la même racine
et le même chemin de workflow. Une seule instance utilise ce fichier.

Au démarrage, Meloetta rétablit les suspensions avant tout lancement et vérifie
les tickets enregistrés auprès du suivi courant. Une relance attend son
échéance ou redevient éligible si elle est échue. La reprise utilise la copie
existante pour lancer une nouvelle tentative via l’adaptateur. Lorsque la
configuration de publication s’applique toujours, le suivi vérifie la même PR
et le même commit.

Les journaux `retry_restored` et `quota_restored` indiquent les échéances
récupérées. `recovery_entry_ignored`, `recovery_review_discarded` et
`recovery_refresh_failed` expliquent les entrées écartées et les validations
reportées. Les erreurs de lecture ou d’écriture sont signalées par
`recovery_read_failed` et `recovery_write_failed`.

## Consulter le tableau de bord local

Lance `meloetta --port 8080` et ouvre `http://127.0.0.1:8080`. Tu peux aussi
définir le port dans l’en-tête YAML de `WORKFLOW.md`.

```yaml
server:
  port: 8080
```

`--port` prime sur `server.port` et le port `0` laisse le système choisir un
port libre. L’événement JSON `dashboard_listening` donne l’adresse effective.
L’écoute est limitée à `127.0.0.1` et se configure au démarrage. Sans port
configuré, l’orchestrateur fonctionne sans serveur. Si l’ouverture du port
échoue, `dashboard_failed` signale l’erreur et l’orchestration continue.

La page Pulse Terminal affiche les cumuls de tokens et de durée pour l’ensemble
du service, puis par agent (`Antigravity`, `Codex`, `Claude`, `Grok`). Chaque
carte (tentatives actives, relances et derniers résultats) affiche le titre du
ticket aux côtés de son identifiant. Les derniers résultats se filtrent côté
client (`Tous`, `PR prêtes`, `Échecs`) sans interrompre le flux SSE. Chaque
tentative active affiche sa durée en direct, ses compteurs dès qu’ils sont
disponibles ainsi que l’action normalisée en cours (`$` commande, `>` outil,
sinon `Fichier`, `Message`, `Réflexion` ou `Cycle`), mise à jour en direct via
SSE. Pour chaque publication suivie, elle indique le dernier état CI observé,
son horodatage et le lien du run GitHub Actions dès qu’il est disponible.

Les résultats sont triés du plus récent au plus ancien, par pages de sept
sur ordinateur et de trois sur mobile. Sur mobile, le menu **⋯** regroupe les
actions. Le champ facultatif `last_attempt` conserve l’agent (`agent_kind`) et
la durée (`seconds_running`) de la dernière tentative terminée. Les historiques
antérieurs restent lisibles. Les tentatives actives indiquent aussi la limite
de tours configurée (`max_turns`).

Les boutons **Rafraîchir** et **Drainer** appellent, sur la même origine,
`POST /api/v1/refresh` et `POST /api/v1/drain`. Le drain demande une seconde
confirmation. Lorsque plusieurs workflows partagent le port, `/` sert le même
bundle et `GET /api/v1/workflows` décrit l’instance (rangs, préfixes
`/workflows/<rang>/`, compteurs, créneaux, tokens et activité assainie, sans
secret). Le hub affiche les deux activités en cours les plus récentes par
workflow (`GH-104 $ commande · GH-107 > outil`) ou, à défaut, la première
relance disponible. Les tuiles indiquent la prochaine relance, le nombre de CI
vertes parmi les PR prêtes et un identifiant d’échec définitif lorsque ces
données sont présentes. Le catalogue ajoute pour cela `next_retry_at`, `ci_ok`
et `failed_identifier` (nuls s’ils manquent).
Le drain de l’instance passe par `POST /workflows/1/api/v1/drain`. En
mode mono-workflow, `/api/v1/workflows` reste une route de ticket et répond
`404`.

Meloetta conserve les tokens cumulés, la durée des tentatives terminées par
agent et les 50 derniers résultats de tickets distincts, dont le dernier état
de revue et de CI observé. Redémarre avec la même racine, le même chemin de
workflow et le même dépôt pour les retrouver. La collecte se poursuit même
lorsque le serveur HTTP est désactivé.

Le fichier privé `.meloetta-observability-*.json` sous `workspace.root` est
remplacé atomiquement à chaque mise à jour des données enregistrées. Il contient
des métadonnées de ticket filtrées, avec les raisons libres et la timeline
d’activité réservées à la session en cours. Si le fichier est absent ou
inutilisable, `observability_read_failed` signale un démarrage avec un
historique vide. Une erreur d’écriture produit `observability_write_failed`.
Les relances et suspensions de quota utilisent leur fichier de reprise dédié.

La granularité dépend du flux natif de l’agent. Codex peut fournir le texte des
étapes de `Réflexion`. Pour cette catégorie, le
[mode headless d’Antigravity](https://antigravity.google/docs/cli/headless/)
(`agy --output-format stream-json`) fournit uniquement le compteur
`usage.thinking_tokens`. Meloetta actualise le compte rendu pendant la réponse
Antigravity et ajoute le message assemblé à la clôture de l’étape.

Le tiroir affiche les six étapes les plus récentes en premier. Si davantage
d’étapes sont disponibles, « Afficher tout » déplie l’historique conservé.

Chaque ticket dispose d’une vue détail (`Détails`, alimentée par
`GET /api/v1/{issue_identifier}` et rafraîchie à chaque événement SSE) présentant
l’en-tête du ticket (liens GitHub, PR et CI), l’état courant de la tentative ou
de la relance (incluant `session_id` et l’état tracker `state` sur les entrées
`running`), le dernier compte rendu de tour borné, la timeline
d’activité bornée aux 50 dernières étapes ainsi qu’un aperçu Git en lecture seule
de la copie de travail (branche courante, SHA de `HEAD`, commits locaux en avance
et fichiers modifiés en chemins relatifs ; `null` sans erreur lorsque la copie
est absente, en préparation ou nettoyée). `GET /api/v1/state` (et les événements
SSE `state`) expose également `rate_limits` (`null` tant qu’aucune limite de
débit n’a été observée, ou le dernier instantané JSON assaini) ainsi que
`session_id` et `state` sur chaque entrée `running`. Aucune donnée brute
d’intégration, variable d’environnement, jeton, en-tête d’authentification ou
sortie brute de commande n’est exposée. Le suivi continue entre les tentatives
et les données restent en mémoire jusqu’au redémarrage.
[Contrat du tableau de bord](specs/018-dashboard-activity-git-detail/contracts/dashboard.md) ·
[Contrat API HTTP §13.7.2](specs/GH-81-http-api-refresh-rate-limits/contracts/http-api.md) ·
[Suivi de la CI](specs/015-follow-pull-request-ci/contracts/ci-follow-up.md)

### Déclencher immédiatement un rafraîchissement (`POST /api/v1/refresh`)

Pour forcer immédiatement un cycle de réconciliation et de sondage du tracker
sans attendre la fin du `polling.interval_ms`, appelle localement l’endpoint
same-origin `POST /api/v1/refresh` (lié exclusivement à `127.0.0.1`, corps vide
ou `{}`) :

```sh
curl -i -X POST http://127.0.0.1:8080/api/v1/refresh
```

- **Accepté (`202 Accepted`)** : met en file un cycle immédiat `reconcile` +
  `poll` (avec rechargement préalable de `WORKFLOW.md`) et renvoie
  `{"queued": true, "coalesced": false, "requested_at": "...", "operations": ["poll", "reconcile"]}`.
  Les demandes concurrentes ou reçues pendant qu’un rafraîchissement est déjà en
  attente ou en cours sont fusionnées (`"coalesced": true`).
- **Origine croisée ou hôte non local (`403 Forbidden`)** : même garde
  same-origin que `POST /api/v1/{issue_identifier}/retry`.
- **Corps JSON invalide ou champs inconnus (`400 Bad Request`)**, **méthode non
  autorisée ex. `GET` (`405 Method Not Allowed`)** et **orchestrateur
  indisponible (`503 Service Unavailable`)** : renvoient une enveloppe JSON
  `{"error":{"code":"...","message":"..."}}`.
  [Contrat API HTTP §13.7.2](specs/GH-81-http-api-refresh-rate-limits/contracts/http-api.md)

### Relancer un ticket bloqué sans redémarrer Meloetta

Lorsqu’un ticket est dans un état relançable (**échec définitif**, **relance
planifiée** ou **remise locale**), le panneau **Détails** affiche un bouton
**Relancer** qui permet de le réarmer sans redémarrer Meloetta, sans
interrompre les autres tentatives actives et sans perdre les métriques ni
l’historique en mémoire.

La même opération est disponible localement via l’endpoint same-origin
`POST /api/v1/{issue_identifier}/retry` (lié exclusivement à `127.0.0.1`) :

```sh
curl -i -X POST http://127.0.0.1:8080/api/v1/GH-69/retry
```

- **Échec définitif, relance planifiée ou remise locale (`202 Accepted`)** :
  lève le blocage en mémoire (ou avance l’échéance de relance à maintenant),
  retire de façon sûre un éventuel marqueur `.git/meloetta-local-handoff` (sauf
  si le corps JSON précise `{"clear_local_handoff": false}`), journalise
  `event = "operator_retry_requested"` et déclenche une vérification immédiate
  au cycle suivant.
- **Tentative déjà active ou ticket non relançable (`409 Conflict`)** : refuse
  l’opération sans interrompre la tentative en cours.
- **Ticket inconnu (`404 Not Found`)** : renvoie une erreur JSON cohérente.
- **Origine croisée ou hôte non local (`403 Forbidden`)** : bloque toute requête
  cross-origin.

La relance passe par la réconciliation normale de l’orchestrateur et respecte
intégralement les labels requis, l’état actif/terminal GitHub, les dépendances
`blocked_by`, les suspensions de quota d’agents, `max_concurrent_agents` (ainsi
que `max_concurrent_agents_by_state`) et le rechargement à chaud de
`WORKFLOW.md`. [Contrat de relance opérateur](specs/GH-69-dashboard-ticket-retry/contracts/retry-api.md)

Vite compile l’interface Solid avant son intégration aux paquets Nix et aux
binaires publiés. Depuis les sources, construis-la dans devenv avant de lancer Cargo.

```sh
npm --prefix dashboard ci
npm --prefix dashboard run build
cargo run --locked -- --port 0
```

### Dépannage des statuts courants

- **`antigravity_permission_denied`** (« Action refusée par Antigravity ») :
  une action n’a pas obtenu l’approbation requise en mode headless (y compris
  lorsque `agy` signale le refus sur `stderr` et termine avec un code de sortie
  `0`). Vérifie le diagnostic `stderr`, les règles explicites dans
  `~/.gemini/antigravity-cli/settings.json` (ou via `/permissions`), le mode
  effectif (`antigravity.mode`, `agentMode`, disponibilité du sandbox Linux) et
  `toolPermission` (voir
  [Permissions headless Antigravity](#permissions-headless-antigravity)). Retire
  le label configuré sous `github_publish.blocked.label` sur l’issue GitHub s’il
  est posé, puis relance depuis le panneau **Détails** ou via
  `POST /api/v1/{issue_identifier}/retry`.
- **`agent_quota_wait`** (« En attente de la disponibilité d’un agent ») : tous
  les agents configurés dans `agent.kind` et `agent.fallback` sont en cooldown
  après un épuisement de quota. Vérifie `agent.fallback` dans `WORKFLOW.md` et
  consulte les journaux JSON `agent_suspended` (`agent_kind`, `due_at`,
  `reset_announced`) pour connaître l’échéance de reprise.
- **`issue_refresh_failed`** (« Lecture du ticket impossible ») : échec de
  l’appel API GitHub lors du rafraîchissement du ticket (erreur réseau, jeton
  `MELOETTA_GITHUB_TOKEN` invalide ou insuffisant, ou *rate limit* GitHub).
  Vérifie le champ `reason` dans les journaux JSON `refresh_failed`, puis
  contrôle la connectivité, le jeton ou l’échéance du quota GitHub (un cycle
  immédiat peut être déclenché via `POST /api/v1/refresh`).
- **`max_failures_reached`** (« Plafond d’échecs consécutifs atteint ») : le
  ticket a atteint la limite configurée sous `agent.max_consecutive_failures` et
  cesse d’être relancé automatiquement. Corrige la cause des échecs (panneau
  **Détails**, journaux, lien CI ou commentaire de blocage), retire le label de
  blocage `github_publish.blocked.label` s’il est posé, puis relance depuis le
  panneau **Détails** ou via `POST /api/v1/{issue_identifier}/retry` (ce qui
  remet le compteur d’échecs consécutifs à zéro sans redémarrer le service).

## Passer un ticket en revue

Décommente `github_publish` dans le workflow et renseigne `base` avec la branche
de destination, par exemple `main`. Les noms `meloetta` et `meloetta/*` sont
réservés aux branches des tickets, quelle que soit la casse. Par défaut,
Meloetta publie dans `tracker.provider.repository`. Pour centraliser les issues
dans Arceus et publier dans Rotom, configure par exemple ce workflow.

```yaml
tracker:
  kind: github
  provider:
    repository: monzey/arceus
    token: $MELOETTA_GITHUB_TOKEN
  required_labels: [meloetta, 'repo:rotom']
workspace:
  root: /srv/meloetta/rotom
  source: /srv/git/rotom
github_publish:
  repository: monzey/rotom
  base: main
  branches:
    sources: [feature/, hotfix/]
    targets: [main]
  review:
    label: meloetta
    workflow: nix.yml
```

Le jeton de lecture (`MELOETTA_GITHUB_TOKEN` dans cet exemple) a besoin de
`Issues: Read` sur le tracker. Le jeton dédié `MELOETTA_GITHUB_PUBLISH_TOKEN`
utilise les droits suivants.

| Dépôt | Droits du jeton de publication |
|---|---|
| Publication (Rotom) | `Contents: Read and write` pour la base et le push, `Pull requests: Read and write` pour la PR et la revue. Avec `review`, ajouter `Actions: Read` pour la CI et ses journaux. |
| Tracker (Arceus) | Avec `review` ou un signalement `blocked` actif, ajouter `Issues: Read and write` pour la lecture de l’issue, les labels et les commentaires de blocage. |

Si les deux rôles utilisent le même dépôt, cumule ces droits sur ce dépôt.
Pour les jetons à permissions granulaires, GitHub détaille les droits de
chaque opération. [Documentation GitHub](https://docs.github.com/en/rest/authentication/permissions-required-for-fine-grained-personal-access-tokens)

### Publier depuis un fork

`github_publish.repository` reste le dépôt cible de la PR. `head_repository`,
facultatif et de la forme `owner/repo`, désigne le dépôt qui reçoit la branche
source. S’il est omis, la tête est le dépôt cible et le parcours reste celui
d’un seul dépôt.

```yaml
github_publish:
  repository: organisation/application
  head_repository: monzey/application
  base: main
  branches:
    sources: ["task-{issue}"]
    targets: [main]
```

Les deux dépôts doivent appartenir au périmètre configuré et au même réseau de
forks. Meloetta compare les identifiants de la racine source, pas seulement les
noms. La récupération de la base et des branches cibles reste sur le dépôt
cible. Le push de la branche source va uniquement vers le dépôt de tête. La PR
est ouverte sur la cible avec la tête `owner:branch`. Lorsque les deux dépôts
ont le même propriétaire, la création envoie aussi `head_repo` avec le nom du
dépôt de tête, comme l’exige l’API GitHub.

Un jeton fine-grained ne couvre qu’un propriétaire. `MELOETTA_GITHUB_PUBLISH_TOKEN`
sert aux opérations de PR, à la lecture de la base et au suivi de CI sur la
cible. `MELOETTA_GITHUB_HEAD_TOKEN`, facultatif, sert au push sur le fork
lorsqu’il appartient à un autre propriétaire. S’il est absent, le jeton de
publication est réutilisé. Les deux restent côté hôte et ne sont pas transmis
à l’agent. Droits minimaux : `Contents: Read and write` sur le fork ;
`Contents: Read` et `Pull requests: Read and write` sur la cible ; `Actions: Read`
sur la cible si la CI est suivie, avec les droits de tracker déjà décrits.

GitHub n’injecte pas les secrets du dépôt cible dans un workflow déclenché par
une PR de fork. Actions peut être désactivé sur le fork, et un mainteneur doit
souvent approuver le premier workflow. Le diagnostic de CI signale ces limites.
Meloetta n’élargit pas les jetons et ne bascule pas le workflow vers
`pull_request_target`. [Workflows des dépôts forkés](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflows-in-forked-repositories)

Avec `github_publish` actif, Meloetta clone `workspace.source` puis initialise
chaque nouvelle copie au dernier commit de `github_publish.base` dans le dépôt
de publication, avant les hooks de création et de préparation. La récupération utilise le
jeton de publication côté hôte et préserve le dépôt source. En cas d’échec,
Meloetta supprime la copie provisoire et planifie une relance. Les reprises
conservent leurs commits et fichiers locaux. Sans publication, les nouvelles
copies démarrent au `HEAD` commité de `workspace.source`.

La publication nécessite une identité Git locale pour créer les commits.
Codex utilise les outils dynamiques expérimentaux de son app-server.
Pour une tentative Antigravity, Grok ou Claude, Meloetta ajoute au prompt la
commande `meloetta agent-tool` et le chemin du socket Unix. Autorise cette
commande dans les permissions headless de l’agent (voir l’exemple pour
[Antigravity](#permissions-headless-antigravity)). L’agent lit le lien ou le
diagnostic dans la réponse JSON. Meloetta effectue le push et les appels
GitHub côté hôte avec son jeton dédié.

Après les contrôles prescrits par le workflow, l’agent demande `github_publish`
avec `source`, `target`, `commit` (le SHA complet de HEAD), `title` et une description Markdown
`body` qui suit le workflow du dépôt. Ce dépôt utilise le titre
`GH-<numéro> — <résumé concis>` et son [modèle de PR](.github/PULL_REQUEST_TEMPLATE.md).
À la création, si `title` est omis, il est dérivé du titre du ticket. À la
réutilisation, l’omission conserve le titre de la PR. Les appels historiques
peuvent toujours fournir `summary` et `checks` à la place de `body`.

Le champ `draft: true` crée la PR en brouillon. Une demande explicite déclenche
le push et l’ouverture ou la réutilisation de la PR dans le dépôt de publication.

### Branches et déclaration de PR

`base` désigne uniquement le départ de chaque nouvelle copie. Il reste distinct
des cibles de publication. Le workflow ou un skill choisit le nom exact des
branches dans le périmètre accordé par l’opérateur.

```yaml
github_publish:
  base: main
  branches:
    sources: ["task-{issue}", "feature/"]
    targets: ["feat-*", "fix-*", "ops-*"]
```

Une règle est un nom exact (`main`, `release/stable`) ou un préfixe explicite
terminé par une seule étoile (`feat-*`). L’étoile n’est pas un glob : elle est
finale, le texte qui la précède n’est pas vide, et le nom concret doit être
plus long que ce préfixe. `feat-dashboard` correspond à `feat-*`. `feat-`,
`feat-*`, `fe*at` et `other` ne correspondent pas. La correspondance respecte
la casse. La même syntaxe vaut pour les sources et les cibles. Une source
historique terminée par `/` (`feature/`, `hotfix/`) reste un préfixe, et
`{issue}` est remplacé par le numéro du ticket.

À la création, Meloetta importe `base` et les cibles de nom exact sous
`refs/remotes/meloetta/<cible>`. Il n’énumère pas les branches couvertes par un
préfixe, même si elles existent déjà. Quand l’agent a besoin d’une cible
précise, y compris créée après la copie, il appelle `github_publish` avec
uniquement `{"target":"feat-dashboard"}`. Le service vérifie que le nom est une
référence valide, que la branche existe dans le dépôt de publication et qu’elle
correspond à une règle. Il importe alors seulement
`refs/remotes/meloetta/feat-dashboard`. La lecture Git s’exécute côté hôte avec
le jeton de publication. Les fichiers et commits locaux ne sont pas
réinitialisés. Une cible absente, invalide ou hors périmètre est refusée, sans
push ni PR.

La publication envoie `source`, `target` et `commit`. Le service rafraîchit la
cible exacte avant le push. Une source qui correspond à une cible, sans tenir
compte de la casse, est refusée : les cibles exactes et celles couvertes par un
préfixe sont protégées contre un push direct. La source doit aussi différer de
`base`.

Pour GitHub Flow, avec `main` parmi les cibles exactes, envoyer
`source: feature/cart` et `target: main`. Pour une convention d’équipe, préparer
la cible puis créer la branche locale avec
`git switch -c task-12 refs/remotes/meloetta/feat-dashboard`. En Git Flow, les
noms exacts `develop` et `main` restent utilisables de la même façon.

Un outil externe utilise ses propres accès explicitement configurés. Ne lui
transmets aucun jeton de l’hôte. Pour déclarer sa PR ouverte dans le dépôt
configuré, inclure ce bloc dans sa description en adaptant le tracker,
le numéro et le SHA complet, puis appeler `github_publish` avec uniquement
`source`, `target`, `commit` (HEAD) et `pull_number` (numéro de PR).

```markdown
<!-- meloetta:review -->
Issue: https://github.com/monzey/arceus/issues/12

Commit: `0123456789abcdef0123456789abcdef01234567`
<!-- /meloetta:review -->
```

Conserve `workspace.root/.meloetta-publications/` entre redémarrages et
réserve son écriture au service. Le registre associe tracker et ticket au dépôt
cible, au dépôt de tête lorsqu’il diffère, aux branches réellement choisies, au
SHA et au numéro de PR. Une association historique sans dépôt de tête reste
lisible : la tête est alors le dépôt cible. Une réservation avant le push protège
les reprises après perte de réponse. Une reprise conserve cette cible et cette PR :
un autre nom de cible est refusé. En cas de changement de périmètre, rétablis les
autorisations initiales pour reprendre une PR.

Pour migrer, ajoute `branches` et passe les deux noms à chaque publication.
Garde la cible historique et autorise `"meloetta/GH-{issue}"` ou, pour un
tracker distinct, `"meloetta/tracker/monzey/arceus/GH-{issue}"` dans les sources
pendant la reprise. Consulte `github_review_feedback` avant tout nouveau push.
Sans `branches`, le périmètre par défaut reste limité à cette branche et à
`base`. Les révisions gardent le même numéro et la même paire de branches.

Le bloc de publication contient le lien complet de l’issue d’origine. Pour
lier également la fermeture de l’issue à la fusion dans la branche par défaut,
la description peut employer `Closes monzey/arceus#12`. Le prompt livré utilise
`Closes {{ publication_issue_prefix }}#<numéro>`, qui ajoute le dépôt du tracker
quand il diffère de la destination. [Documentation GitHub](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue)

Meloetta actualise au besoin le bloc contenant le SHA, le statut de validation
et la description rédigée par l’agent. Les notes de revue ajoutées autour sont
conservées. Le résultat donne le lien de la PR ou l’étape en échec.
La même demande peut être rejouée avec le commit conservé dans la copie, y
compris quand Antigravity reprend une copie déjà utilisée par Codex.

Le workflow de Meloetta active `github_publish.review` avec le statut de projet
`In Review` et le fichier de CI `nix.yml` du dépôt de publication. Les workflows
de suivi par issue peuvent configurer un label de routage à la place du statut.
Sans `review`, la publication ou la déclaration termine la tentative sans étape
de remise supplémentaire.
GitHub Actions exécute la suite complète sur la PR brouillon, y compris les tests
qui utilisent un socket local. `github_handoff` vérifie la réussite de la CI pour
la PR et le SHA publiés, marque la PR prête pour revue, puis applique le statut
de revue ou retire le label de routage. Si l’agent termine après une publication vérifiée, Meloetta libère son
créneau et prend en charge les contrôles suivants. Il attend au moins 30 secondes
entre les vérifications, respecte les délais signalés par GitHub et reprend la
remise automatiquement après réussite. Un échec définitif déclenche une reprise
avec le SHA et le lien du run, après le délai de relance habituel. La copie de
travail est conservée.

Si GitHub calcule encore la possibilité de fusionner la PR, Meloetta poursuit
le suivi. Lorsqu’un conflit est confirmé pour le SHA publié, le tableau de bord
affiche « Conflit de fusion avec la branche de base ». Meloetta récupère la
cible associée à la PR depuis GitHub avec son jeton de publication dans un dépôt
temporaire isolé, puis importe `refs/remotes/meloetta/<cible>` dans la copie du
ticket sans modifier le clone source ni les commits locaux. Une panne de
récupération réessaie la synchronisation après un délai croissant. Après import
et délai de relance, l’agent peut fusionner cette référence hors ligne, sans
rebase, exécuter les vérifications du workflow et republier sur la même PR avec
`github_publish` puis `github_handoff`.

Après la remise, Meloetta continue à vérifier les PR ouvertes et prêtes pour
revue qui correspondent à une publication et à une copie du workflow. Si une
évolution de la cible associée introduit un conflit confirmé, il synchronise
cette référence, repasse la même PR en brouillon et réactive le ticket.
La résolution reprend dans la copie existante. Le commit de correction doit
passer la CI avant que la PR soit remise en revue.

Pour demander une révision, écris dans la PR et réactive le ticket dans le tracker.
Le prochain cycle éligible reprend la même copie, même après un redémarrage.
`github_review_feedback` y fournit les revues, les commentaires et les fils
non résolus. La permission `actions: read` permet aussi de lire jusqu’à trois
jobs en échec du dernier run pour le SHA de la PR, avec leur lien, leur étape en
échec et jusqu’à 40 lignes nettoyées par job (4 Kio maximum). Si un log est
indisponible, le job et les autres retours de revue restent accessibles.
Une PR fermée ou fusionnée bloque la révision. Si le retrait
du label échoue, rejoue `github_handoff` avec le même SHA.

### Ajouter une revue automatique avant la remise humaine

Dans le front matter de `WORKFLOW.md`, ajouter le bloc facultatif
`automatic` sous `github_publish.review`. Sans ce bloc, la remise décrite
ci-dessus reste inchangée.

```yaml
github_publish:
  base: main
  review:
    workflow: nix.yml
    label: meloetta
    automatic:
      agent: codex
      max_rounds: 3
      instructions: |
        Compare le diff aux critères du ticket et vérifie les tests concernés.
        Pour chaque correction, indique le fichier, le risque et un exemple.
```

Pour GitHub Projects, remplacer `label` par le `status` de destination,
par exemple `In Review`. Choisir un agent déjà configuré dans `agent.kind`
ou `agent.fallback` avec accès aux outils de publication. Les permissions
GitHub et la CI requise sont celles de la revue humaine. Les instructions
peuvent préciser un skill installé ou un service de revue autorisé par le
projet. Son installation, ses accès et les données qu’il peut recevoir
relèvent du projet.

Après `github_publish`, l’appel habituel du développeur à `github_handoff`
avec le commit signale `automatic_review_pending`. Terminer la tentative.
Meloetta vérifie la PR ouverte, son SHA, le HEAD local et la CI, puis
lance une nouvelle session avec le ticket et les instructions de revue.
La session partage la copie de travail et les permissions système de
l’agent. Elle doit la laisser intacte. Meloetta refuse la publication
depuis le rôle de relecteur.

Le relecteur consulte `github_review_feedback` avec `{}`, examine le diff
avec les outils du projet puis appelle `github_handoff` une seule fois.
Voici un exemple de verdict pour ce rôle.

```json
{
  "commit": "0123456789abcdef0123456789abcdef01234567",
  "verdict": "changes_requested",
  "observations": "Dans src/parser.rs, traiter le cas d’une entrée vide et ajouter un test."
}
```

Le verdict vaut `approve` ou `changes_requested`. Fournir un texte non vide
de 8192 octets maximum, éventuellement avec des liens, sans secret. La
décision prend effet à la fin réussie de la tentative. Après accord,
Meloetta revérifie la même PR, le SHA et la CI avant la remise. Une demande
de corrections transmet les observations au développeur dans sa copie.
Il publie un nouveau commit sur la même PR pour une nouvelle revue.

`max_rounds` est un entier positif qui inclut la première revue et les
relances sur erreur transitoire. Les quotas suspendent le relecteur choisi.
Une limite épuisée sans accord, un verdict absent ou une PR fermée bloquent
la remise. Examiner le blocage puis utiliser la relance opérateur pour
ouvrir un nouveau cycle. Les étapes, compteurs, cibles et observations du
cycle en cours utilisent le fichier de reprise décrit plus haut. Une
tentative interrompue sans décision enregistrée peut être rejouée. Pour un
service externe, dédupliquer ses appels par PR et SHA.

### Signaler les blocages définitifs sur l’issue GitHub

Pour rendre visibles dans GitHub et `gh-dash` les tickets passés en échec
définitif (permissions headless refusées, échec irrécupérable, PR fermée ou
bloquée, erreur de préparation ou de prompt), ajoute la section optionnelle
`blocked` sous `github_publish` :

```yaml
github_publish:
  base: main
  blocked:
    label: meloetta-blocked   # optionnel : label posé sur l’issue ouverte
    comment: true             # optionnel (défaut false) : commentaire synthétique dédupliqué
```

Cette option utilise `MELOETTA_GITHUB_PUBLISH_TOKEN` et requiert la permission
`Issues: Read and write` sur le dépôt du tracker. Sans section `blocked` (ou sans `label`
ni `comment: true`), Meloetta n’effectue aucun appel d’écriture supplémentaire.
Les modifications valides de `github_publish.blocked` dans `WORKFLOW.md` sont
appliquées à chaud sans interrompre le suivi CI en cours.

Lors d’un blocage définitif sur une issue encore ouverte :

- si `blocked.label` est configuré, Meloetta pose ce label (s’il est absent) et
  **conserve le label de routage** afin que l’issue reste visible dans les vues
  filtrées sur le routage ; `blocked.label` doit être non vide, sur une seule
  ligne et distinct des labels de `tracker.required_labels` ; tout ticket
  portant `blocked.label` est exclu de l’éligibilité afin d’éviter toute boucle
  de relance, y compris après un redémarrage (retire le label de blocage après
  correction et redémarre le service si nécessaire pour autoriser une reprise) ;
- si `blocked.comment` vaut `true`, Meloetta publie un commentaire concis et
  sanitisé indiquant l’agent concerné, le motif lisible et, s’il existe, un
  extrait borné sans secret ni sortie brute d’agent ; un marqueur HTML
  déterministe (`<!-- meloetta:blocked reason=... -->`) empêche de republier un
  doublon si le même motif survient de nouveau ;
- toute erreur d’API GitHub pendant ce signalement est journalisée en
  avertissement structuré (`event = "blocked_report_failed"`) sans interrompre
  l’orchestrateur ni relancer le ticket bloqué.

[Contrat de publication](specs/004-publish-pull-request/contracts/github-publish.md) ·
[Contrat de revue](specs/007-resume-pull-review/contracts/github-review.md) ·
[Signalement des blocages](specs/GH-70-blocked-issue-reporting/contracts/blocked-reporting.md) ·
[Commande Antigravity](specs/013-antigravity-publication/contracts/command.md)

## Recevoir des notifications via ntfy

Pour être prévenu lorsque Meloetta tourne en arrière-plan (en local ou sur un
VPS), ajoute la section top-level optionnelle `notifications` dans `WORKFLOW.md`
(distincte de `hooks`, qui reste dédiée au cycle de vie des workspaces) :

```yaml
notifications:
  ntfy:
    url: $MELOETTA_NTFY_URL          # URL complète du topic (obligatoire si ntfy activé, $VAR recommandé)
    token: $MELOETTA_NTFY_TOKEN      # optionnel (envoyé en Authorization: Bearer ...)
    events: [pr_published, review_ready]  # défaut ; accepte aussi ci_failed, attempt_failed, quota_wait
    timeout_ms: 10000                # défaut 10000, strictement positif
```

- **Optionnel et sans outil externe** : sans section `notifications` (ou sans
  fournisseur activé), aucune notification n’est envoyée et aucun prérequis
  supplémentaire n’est exigé. L’adaptateur `ntfy` utilise le client HTTP intégré
  de Meloetta avec les redirections désactivées.
- **Validation et variables d’environnement** : `url` et `token` résolvent les
  références `$VAR_NAME` (une variable absente ou vide est traitée comme
  manquante : erreur de validation pour `url`, absence d’en-tête `Authorization`
  pour `token`). `url` doit être une URL HTTP(S) valide avec un chemin de topic
  non vide, `timeout_ms` doit être strictement positif, et seuls les événements
  connus (`pr_published`, `review_ready`, `ci_failed`, `attempt_failed`,
  `quota_wait`) sont acceptés.
- **Événements et déduplication** :
  - `pr_published` et `review_ready` sont actifs par défaut, avec déduplication
    indépendante par `(issue_id, commit)` pour chaque type d’événement (un même
    SHA peut produire `pr_published` puis `review_ready`, un rejeu ne duplique
    pas, et un nouveau SHA déclenche une nouvelle notification) ;
  - `ci_failed` (échec définitif d’une vérification CI suivie, lien `Click` vers
    le run CI si disponible), `attempt_failed` (échec définitif incluant
    `review_pull_blocked` et `max_failures_reached`, lien `Click` vers l’issue ou
    la PR) et `quota_wait` (tous les agents configurés suspendus pour quota
    épuisé avec au moins un ticket en attente, dédupliqué par échéance `due_at`)
    sont désactivés par défaut et activables dans `events`.
- **Asynchrone, borné et non bloquant** : les envois s’exécutent en arrière-plan
  dans une file FIFO bornée (32 notifications en attente ou en vol par défaut).
  En cas de saturation, les notifications excédentaires sont immédiatement
  abandonnées sans attendre (`event = "notification_dropped"`). Les erreurs
  réseau, les statuts HTTP non-2xx et les délais dépassés produisent un
  avertissement structuré (`event = "notification_failed"`) sans interrompre ni
  retarder l’orchestration.
- **Confidentialité et rechargement à chaud** : toutes les variables `$VAR_NAME`
  déclarées dans `notifications` sont retirées de l’environnement des hooks
  workspace et des quatre agents (`codex`, `antigravity`, `grok`, `claude`). Le
  jeton et l’URL complète du topic sont expurgés de tous les diagnostics, y
  compris lorsque la bibliothèque HTTP inclut l’URL dans son erreur. Les
  modifications valides dans `WORKFLOW.md` s’appliquent à chaud ; une
  configuration invalide est rejetée en conservant la dernière configuration
  valide.

[Contrat des notifications](specs/GH-50-ntfy-notifications/contracts/notifications.md)

## Publier une version

Le [workflow de release](.github/workflows/release.yml) se déclenche lorsqu’un
tag stable `vX.Y.Z` est poussé. Il teste le code du tag, compile le binaire
statique, valide l’archive et attache l’archive et sa somme à la release.
Le même workflow peut être lancé manuellement depuis l’onglet Actions avec un
tag existant si le déclenchement automatique n’a pas eu lieu.

### Proposer la mise à jour dans Bonsly

À chaque push de tag `v*`, [Bump Bonsly](.github/workflows/bump-bonsly.yml)
propose une PR vers `monzey/bonsly:master` pour `flake.nix` et
`flake.lock` à la racine du dépôt. Il épingle `meloetta` sur `refs/tags/<tag>`, y compris
lorsque l'entrée est écrite `github:monzey/meloetta/<tag>`. Les autres
entrées racine, dont `bonsly-private`, restent inchangées. La fermeture de
dépendances propre à Meloetta peut suivre cette révision. La fusion reste
manuelle après validation par la CI de Bonsly.

Dans les secrets Actions de Meloetta, configurer `BONSLY_BUMP_TOKEN` avec
un jeton dédié ayant les droits suivants.

| Dépôt | Droits requis |
|---|---|
| `monzey/bonsly` | Contents et Pull requests en lecture et écriture |
| `monzey/meloetta` | Contents en lecture pour la résolution Nix |

Pour reprendre une publication, lancer **Actions → Bump Bonsly → Run workflow**
avec le tag existant dans `tag`, ou sélectionner ce tag comme référence
et laisser le champ vide. Utiliser un nom de version Git commençant par
`v` composé de lettres ASCII, chiffres, points, tirets, `_` ou `+`.
Chaque tag réutilise sa branche `automation/meloetta-<tag>` et sa PR ouverte.

## Licence

Meloetta est distribué sous licence [Apache-2.0](LICENSE). Les mentions
d’attribution de Symphony et de Spec Kit figurent dans [NOTICE](NOTICE).
Les fichiers repris de Spec Kit restent soumis à leur [licence MIT](LICENSES/spec-kit-MIT.txt).
