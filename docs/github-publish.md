# Publication et revue sur GitHub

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

## Publier depuis un fork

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
[Antigravity](cli-agents.md#permissions-headless-antigravity)). L’agent lit le lien ou le
diagnostic dans la réponse JSON. Meloetta effectue le push et les appels
GitHub côté hôte avec son jeton dédié.

Après les contrôles prescrits par le workflow, l’agent demande `github_publish`
avec `source`, `target`, `commit` (le SHA complet de HEAD), `title` et une description Markdown
`body` qui suit le workflow du dépôt. Ce dépôt utilise le titre
`GH-<numéro> — <résumé concis>` et son [modèle de PR](../.github/PULL_REQUEST_TEMPLATE.md).
À la création, si `title` est omis, il est dérivé du titre du ticket. À la
réutilisation, l’omission conserve le titre de la PR. Les appels historiques
peuvent toujours fournir `summary` et `checks` à la place de `body`.

Le champ `draft: true` crée la PR en brouillon. Une demande explicite déclenche
le push et l’ouverture ou la réutilisation de la PR dans le dépôt de publication.

## Branches et déclaration de PR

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

## Ajouter une revue automatique avant la remise humaine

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
      fallback: [grok]
      max_rounds: 3
      instructions: |
        Compare le diff aux critères du ticket et vérifie les tests concernés.
        Pour chaque correction, indique le fichier, le risque et un exemple.
```

Pour GitHub Projects, remplacer `label` par le `status` de destination,
par exemple `In Review`. Choisir un agent déjà configuré dans `agent.kind`
ou `agent.fallback` avec accès aux outils de publication. `fallback` est
facultatif et liste, dans l’ordre, d’autres agents déjà présents dans
`agent.kind` ou `agent.fallback`. Sans ce champ, ou avec une liste vide,
seul `agent` relit. Un agent inconnu, un doublon ou un agent qui n’est pas
configuré empêche le chargement du workflow. Les permissions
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
relances sur erreur transitoire. Si le relecteur de tête est suspendu pour
quota et qu’un agent de `fallback` peut publier, la revue continue sur le
premier agent libre de cette liste sans attendre le reset du principal. La
tentative reprend depuis l’agent suspendu. Si tous les agents de cette
préférence qui peuvent publier sont suspendus, la revue attend l’échéance
la plus proche parmi eux. Un quota ne compte pas dans `max_rounds` et ne
bloque pas la pull request avant un verdict. Une limite épuisée sans accord,
un verdict absent ou une PR fermée bloquent la remise. Examiner le blocage
puis utiliser la relance opérateur pour ouvrir un nouveau cycle. Les étapes,
compteurs, cibles et observations du
cycle en cours utilisent le fichier de reprise décrit plus haut. Une
tentative interrompue sans décision enregistrée peut être rejouée. Pour un
service externe, dédupliquer ses appels par PR et SHA.

## Signaler les blocages définitifs sur l’issue GitHub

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

[Contrat de publication](../specs/004-publish-pull-request/contracts/github-publish.md) ·
[Contrat de revue](../specs/007-resume-pull-review/contracts/github-review.md) ·
[Signalement des blocages](../specs/GH-70-blocked-issue-reporting/contracts/blocked-reporting.md) ·
[Commande Antigravity](../specs/013-antigravity-publication/contracts/command.md)
