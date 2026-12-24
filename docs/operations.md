# Exploitation et workflows

## Utiliser GitHub Projects v2 comme tracker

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
[docs/github-project-adapter-profile.md](github-project-adapter-profile.md).

## Charger plusieurs workflows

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
[configuration GitHub](github-publish.md). Les variables de jeton du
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

## Actualiser le workflow depuis Git

Place le fichier passé à `--workflow` dans le clone dédié `workspace.source`.
À chaque cycle de poll, Meloetta lance au plus une synchronisation en arrière-plan
par workflow. Le clone doit avoir une branche active qui suit son distant ou porte
le même nom que la branche sur `origin`. Seules les avances rapides sont appliquées.
Les copies en cours sous `workspace.root` restent intactes.

Pour un dépôt GitHub privé, utilise une URL `https://github.com/organisation/dépôt.git`
sans identifiants. Le jeton `MELOETTA_GITHUB_PUBLISH_TOKEN` doit pouvoir lire le
contenu du dépôt. Git le reçoit par un assistant temporaire pendant le transfert.
En cas de divergence, de conflit local ou de panne, vérifie
`workflow_source_refresh_failed`. La relecture locale continue, y compris sans distant.

Après synchronisation, Meloetta relit le fichier et applique la cadence, les
instructions et les options d’agent aux prochaines exécutions. En instance multiple,
si le dépôt tracker, `workspace.source` ou `workspace.root` change, Meloetta
journalise `workflow_restart_required` et garde le workflow précédent pour les
lancements jusqu’à correction ou redémarrage.

## Arrêt progressif avant maintenance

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

## Dépendances d’issues GitHub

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

## Concurrence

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
[contrat des journaux](../specs/009-codex-session-metrics/contracts/session-metrics.md)
décrit les valeurs et leur unité.

## Plafond d’échecs consécutifs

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

[Contrat des notifications](../specs/GH-50-ntfy-notifications/contracts/notifications.md)
