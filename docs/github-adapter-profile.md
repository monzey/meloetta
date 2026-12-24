# Profil de l’adaptateur GitHub

Ce profil décrit le contrat de Meloetta pour GitHub Issues selon [Symphony
§11.2–11.4](../SPEC.md#112-adapter-responsibilities). Les outils de publication
et de revue sont des extensions optionnelles du [§10.5](../SPEC.md#105-approval-tool-calls-and-user-input-policy).

## Configuration et périmètre

| Clé dans WORKFLOW.md | Valeur et défaut |
| --- | --- |
| `tracker.kind` | Obligatoire : `github` pour ce profil (voir aussi [github-project-adapter-profile.md](github-project-adapter-profile.md) pour `github_project`). |
| `tracker.provider.repository` | Obligatoire, sans défaut. Un seul dépôt `owner/repository`. Chaque segment accepte les lettres et chiffres ASCII ainsi que `-_.`, à l’exclusion de `.` et `..`. |
| `tracker.provider.assignee` | Facultatif, aucun filtre par défaut. Login littéral non secret, par exemple `monzey`. Après suppression des espaces périphériques, seules les chaînes non vides de lettres et chiffres ASCII ou de tirets sont acceptées. Ni `@`, ni `$VAR`, ni `null`. Normalisé en minuscules ASCII. |
| `tracker.provider.token` | Obligatoire, sans défaut. Référence `$VAR`, avec un nom composé de lettres et chiffres ASCII ou de `_` et commençant par une lettre ou `_`. La variable doit contenir une valeur non blanche. `MELOETTA_GITHUB_TOKEN` est le nom utilisé par le workflow du dépôt. |
| `tracker.required_labels` | Liste obligatoire et non vide après normalisation. Tous les labels sont requis pour le routage. |
| `tracker.active_states`, `tracker.terminal_states` | Défauts `[open]` et `[closed]`. Ce sont les seules listes acceptées après suppression des blancs, conversion en minuscules et déduplication. |

Les clés supplémentaires de `tracker.provider` sont conservées lors du chargement
et le client GitHub utilise `repository`, `token` et le filtre facultatif `assignee`. Il utilise
l’API `https://api.github.com` et adresse les issues sous `/repos/{owner}/{repository}/issues`.
La sélection dépend du dépôt, de l’affectation éventuelle, de l’état et de tous les labels de routage.
Utilise un jeton limité au dépôt avec la permission `Issues: Read`, y compris
pour la lecture des dépendances natives. Le service résout le secret côté hôte.
[Permissions de l’API des dépendances](https://docs.github.com/en/rest/issues/issue-dependencies#list-dependencies-an-issue-is-blocked-by)

## Lectures, pagination et quotas

- La liste demande `per_page=100` et l’état voulu, ou `state=all` pour plusieurs
  états, puis filtre localement. Une liste d’états vide évite tout appel. La
  lecture directe utilise `GET /issues/{number}` sous le dépôt configuré. Le
  rafraîchissement vérifie le numéro retourné et l’ID du ticket connu.
- Les dépendances utilisent `GET /issues/{number}/dependencies/blocked_by` avec
  `per_page=100`. La liste et les dépendances suivent `Link: …; rel="next"`
  jusqu’à la dernière page, sans plafond fixe de pages. Les liens relatifs sont
  résolus depuis la page courante. Une URL répétée, un lien `next` invalide ou un
  changement d’origine provoque une erreur. Les URL contenant un nom
  d’utilisateur ou un mot de passe sont rejetées.
- Les requêtes HTTP sont authentifiées par bearer, sans redirection automatique,
  avec un délai de 10 s par requête. Chaque client de lecture sérialise ses
  requêtes jusqu’à réception des en-têtes. Sur `429`, `Retry-After` numérique
  ou `X-RateLimit-Remaining: 0`, il mémorise une échéance et refuse les appels
  suivants jusqu’à celle-ci. Le délai prend le maximum de `Retry-After` en
  secondes et du délai jusqu’à `X-RateLimit-Reset` si le quota est épuisé.
  À défaut d’indication exploitable, il vaut 60 s, avec un minimum de 1 s.
  Une réponse réussie compte pour la lecture courante même si ses en-têtes
  déclenchent un délai. Les quotas GitHub dépendent du jeton et de l’API.
  [Limites de l’API REST GitHub](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api)

## Normalisation d’une issue

À chaque lecture, y compris par identifiant, le filtre compare `assignees[].login`
sans tenir compte de la casse. Une correspondance suffit, même en cas
d’affectation multiple. Sans correspondance (liste absente ou vide comprise),
le ticket reste visible avec `dispatchable=false`, sans lecture des dépendances.
La réconciliation et les reprises utilisent ce résultat actualisé.
Le champ singulier `assignee_id` reste nul.

| Champ | Règle |
| --- | --- |
| `id`, `identifier`, `native_ref` | ID numérique global de l’issue sous forme de chaîne décimale, identifiant `GH-<number>` et objet `{"number": <number>}`. Le numéro est propre au dépôt. |
| `title`, `description`, `url` | `title` est requis et non blanc. `body` et `html_url` deviennent `description` et `url`, avec `null` en leur absence. |
| `state`, `labels` | L’état conserve l’orthographe GitHub. Les comparaisons d’état retirent les espaces aux extrémités et ignorent la casse. Les noms de labels sont ainsi normalisés, puis filtrés pour éliminer les valeurs vides, triés et dédupliqués. |
| `priority`, `assignee_id`, `branch_name` | `null`. Les issues GitHub du profil sont à priorité inconnue. Le tri les départage par date de création, dates absentes en dernier, puis par identifiant. |
| `created_at`, `updated_at` | La chaîne source est conservée si elle se parse en instant RFC 3339, sinon `null`. |
| `blocked_by` | Pour une issue dans un état actif satisfaisant le filtre d’affectation et portant tous les labels requis, chaque dépendance fournit `id` (ID GitHub décimal), `identifier` (`GH-N` dans le même dépôt, `owner/repo#N` pour un autre dépôt identifié) et `state` (orthographe GitHub). Sans `repository_url`, l’identifiant reste `GH-N`. La collection est vide hors routage, sans dépendance, ou si la première page renvoie `501` sans signal de quota. Un `404` ou un `501` sur une page suivante fait échouer la lecture. |
| `dispatchable` | Pour une issue dont les dépendances sont lues, vaut `true` si tous les bloqueurs sont terminaux, ou si la liste est vide. Sans lecture des dépendances, le champ reflète le filtre d’affectation et l’ordonnanceur applique séparément l’état actif, les labels requis et l’exclusion via `github_publish.blocked.label`. |

Une entrée correctement décodée et signalée par `pull_request` est ignorée
(et donne `None` en lecture directe). Un ID ou un numéro nul, un titre ou un
état blanc, un champ requis absent ou mal typé, une dépendance invalide ou une
identité incohérente invalident la lecture entière. Les dates absentes ou
non conformes à RFC 3339 suivent le repli du tableau lorsqu’elles sont
décodables. Meloetta ne distribue pas de liste partielle sur erreur de lecture.
Un échec de réconciliation conserve les tentatives en cours et un échec du
nettoyage initial est journalisé.

## Pièces jointes du ticket

Le listage et le rafraîchissement ne téléchargent aucun fichier. À la préparation
d’une tentative, le corps puis les commentaires d’issue sont parcourus hors
blocs de code. Les images Markdown et HTML, ainsi que les liens Markdown vers
une source autorisée, sont limités à 8 téléchargements et 16 entrées pour
l’ensemble corps + commentaires + artifacts, 5 Mio et 10 s chacun, avec au plus
3 redirections. Un lien Markdown hors liste n’est pas compté.

Les hôtes initiaux acceptés sont `github.com/user-attachments/assets/…`,
`github.com/user-attachments/files/<id>/<nom>`,
`github.com/<owner>/<repo>/releases/download/<tag>/<fichier>`,
`api.github.com/repos/<owner>/<repo>/releases/assets/<id>` numérique,
`github.com/<owner>/<repo>/blob/<ref>/<chemin>?raw=true`,
`github.com/<owner>/<repo>/raw/<ref>/<chemin>`,
`user-images.githubusercontent.com`, `private-user-images.githubusercontent.com`
et `raw.githubusercontent.com` pour ce seul dépôt. Les liens `blob?raw=true` et
`/raw/` sont ramenés à `raw.githubusercontent.com` du même dépôt avant l’échange.
`objects.githubusercontent.com` et `release-assets.githubusercontent.com` ne sont
acceptés qu’en cible de redirection.

Pour un asset privé `user-attachments/assets`, une lecture
`Accept: application/vnd.github.html+json` du corps, ou le `body_html` du
commentaire, fournit l’URL signée `private-user-images.githubusercontent.com`.
Cette lecture n’est pas suivie si elle redirige. L’asset d’API est demandé avec
`Accept: application/octet-stream`. Le jeton accompagne le premier saut vers le
contenu brut du dépôt, l’URL de release, l’URL d’asset d’API et
`user-attachments/files`. Il n’accompagne ni une URL signée, ni un saut après
redirection. Les commentaires sont lus par
`GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100`, au plus trois
pages. Si le corps contient déjà 16 références, ils ne sont pas demandés. Un
échec de cette lecture laisse le corps disponible.

Si le budget le permet, Meloetta lit ensuite une seule page via
`GET /repos/{owner}/{repo}/issues/{number}/artifacts?per_page=N` avec le jeton
de lecture (`Issues: Read`). N est le minimum des deux quotas restants.
La réponse est un tableau JSON sans pagination par `Link`, limité à N × 5 Mio
plus 1 Mio pour les métadonnées, avec un délai de 10 s et sans redirection.
Une erreur (dont 404, 501, quota ou réponse invalide) est journalisée sans
perdre les pièces déjà lues.

Le champ `body` de chaque artifact accepté fournit le contenu du fichier.
`embedded_html` donne un fichier `.html`, `generic` un `.txt` et `plan` un `.md`.
Pour ces deux derniers, un suffixe explicite `.txt` ou `.md` est prioritaire.
Le nom est assaini et indexé dans `issue.attachments`. Les types `link` et
inconnus sont ignorés. Le HTML reste du texte sans rendu ni exécution.

PNG, JPEG, WebP et PDF (`%PDF-`) sont reconnus par leur signature. Un SVG doit
être un document bien formé de racine `svg`, sans `<!DOCTYPE>` ni `<!ENTITY>`.
Un `.html`, `.htm`, `.txt`, `.log`, `.md`, `.json`, `.yaml`, `.yml`, `.toml`, `.csv`, `.diff` ou
`.patch` est accepté s’il est de l’UTF-8 sans octet nul. L’extension vient du
nom d’URL, sinon du libellé du lien. Les exécutables, archives et binaires
inconnus sont refusés. Les fichiers vont dans `.meloetta/attachments/`. Les
échecs restent visibles dans `issue.attachments` et la tentative continue. Le
même traitement d’hôtes et de formats, dans `.meloetta/review-attachments/`,
s’applique au retour de `github_review_feedback` ; le champ `bodyHTML` n’est pas
renvoyé à l’agent.

## Diagnostics de configuration et de lecture

Les diagnostics Rust sont des `String`. Les catégories ci-dessous reprennent
celles de [Symphony §11.4](../SPEC.md#114-error-handling-contract) et servent de
correspondance documentaire. Les accolades indiquent une partie variable du
diagnostic. Pour `GH-{number} dependencies: {reason}`, appliquer la catégorie
de `reason`. Le préfixe indique pour quel ticket la lecture des dépendances
a échoué.

| Forme publique | Catégorie stable | Message lisible |
| --- | --- | --- |
| `expected GitHub tracker with an owner/repository scope`, si `kind` diffère de `github` | `unsupported_tracker_kind` | Le type de tracker doit être `github`. |
| Même message avec `kind: github`, ou `invalid repository` | `invalid_tracker_config` | Le dépôt doit être au format `owner/repository`. |
| `workflow must start with YAML front matter` / `unterminated workflow front matter` | `invalid_tracker_config` | Ouvre et ferme le bloc YAML du workflow avec `---`. |
| `invalid or unsupported workflow configuration` pour la configuration du tracker | `invalid_tracker_config` | Le YAML ou la forme des champs est invalide. Vérifie les clés requises et les types. |
| `states and routing labels must be configured` | `invalid_tracker_config` | Renseigne les états et au moins un label de routage. |
| `GitHub tracker requires open and closed states` | `invalid_tracker_config` | Utilise `open` comme état actif et `closed` comme état terminal. |
| `tracker token must use a $VARIABLE reference` | `invalid_tracker_config` | Indique une référence à une variable d’environnement pour le jeton. |
| `tracker credential is missing` | `missing_tracker_secret` | Charge une valeur non blanche dans la variable référencée. |
| `invalid GitHub API URL` à la construction du client | `invalid_tracker_config` | L’adresse de base du client GitHub est invalide. |
| `cannot initialize GitHub HTTP client` / `GitHub request failed` | `tracker_request` | L’initialisation du client ou la requête HTTP a échoué. |
| `invalid GitHub ticket identifier` / `GitHub ticket number missing` | `tracker_request` | La cible de la lecture est invalide. Utilise un identifiant canonique `GH-N` ou une référence d’issue contenant le numéro. |
| `GitHub read failed with HTTP {status}` pour `429` (ou autre statut avec un signal de quota connu) | `tracker_rate_limited` | GitHub limite les requêtes. Attends l’échéance indiquée ou le délai de repli. |
| `GitHub rate limit still active` | `tracker_rate_limited` | Le délai de quota mémorisé par le client est en cours. |
| `GitHub read failed with HTTP {status}` dans les autres cas | `tracker_status` | GitHub a renvoyé un statut HTTP d’échec. Pour `401` ou `403`, vérifie le jeton et ses permissions. Un `403` seul ne permet pas de déduire un quota. |
| `invalid GitHub issue` / `invalid GitHub issue page` / `invalid GitHub dependency page` | `tracker_response` | La réponse ne contient pas une issue ou une page exploitable. |
| `GitHub returned an invalid ticket` / `GitHub returned a different ticket` | `tracker_response` | Les champs obligatoires de l’issue ou son identité sont incohérents. |
| `GitHub returned an invalid dependency` / `GitHub returned an invalid dependency repository` | `tracker_response` | L’identité, l’état ou le dépôt d’un bloqueur est invalide. |
| `GitHub pagination loop` / `GitHub pagination changed origin` | `tracker_pagination` | Le lien suivant boucle, change d’origine ou contient des identifiants. |
| `invalid GitHub pagination header` / `invalid GitHub next link` / `invalid GitHub next URL` | `tracker_pagination` | L’en-tête de pagination ou son lien suivant est invalide. |

## Outils natifs

Les opérations sont attachées à la tentative et à sa configuration effective.
Le contexte interne fournit le ticket et sa copie. Les arguments ne permettent
de choisir ni le dépôt ni le numéro d’issue. Le workflow autorise les branches
via `github_publish.branches` dans le dépôt de publication, éventuellement
distinct du tracker. `base` reste le départ de la copie. Chaque entrée de
`sources` et de `targets` est un nom exact ou un préfixe explicite terminé par
une seule étoile (`feat-*`) : le préfixe n’est pas vide et le nom concret doit
être plus long. L’étoile finale n’est pas un glob. Une source terminée par `/`
reste un préfixe historique. `{issue}` désigne le numéro du ticket. La
correspondance respecte la casse. Une source qui correspond à une cible, sans
tenir compte de la casse, est refusée, de même qu’une source égale à `base`.
Les cibles exactes sont importées à la création sous
`refs/remotes/meloetta/<cible>`. Un préfixe n’est pas énuméré : l’agent demande
la branche exacte, et le service la relit avant chaque publication. Voir
[configuration et migration](github-publish.md#branches-et-déclaration-de-pr).

`github_publish` est exposé si le bloc homonyme définit `base`. Les deux autres
outils requièrent aussi `github_publish.review` avec un `label` de routage et
un nom de fichier `workflow` en `.yml` ou `.yaml`. Le jeton hôte
`MELOETTA_GITHUB_PUBLISH_TOKEN` est obligatoire, distinct du jeton de lecture.
Sans `head_repository`, limite-le au dépôt avec `Contents: Read and write` et
`Pull requests: Read and write`. Avec un fork, ce jeton couvre la cible
(`Contents: Read`, `Pull requests: Read and write`, et `Actions: Read` pour la
CI) et `MELOETTA_GITHUB_HEAD_TOKEN` couvre le push sur le fork
(`Contents: Read and write`). Pour la revue, ajoute `Issues: Read and write`
afin de retirer le label. Le
[signalement optionnel des blocages](github-publish.md#signaler-les-blocages-définitifs-sur-lissue-github)
est effectué par le service et requiert aussi `Issues: Read and write`.

| Outil | Objet JSON d’entrée | Effets et texte renvoyé en cas de succès |
| --- | --- | --- |
| `github_publish` (préparation) | Uniquement `{"target":"<branche>"}`. Le nom est un nom court, pas une référence `refs/`. | Vérifie le nom, la règle du workflow et l’existence de la branche dans le dépôt de publication. Importe seulement `refs/remotes/meloetta/<target>` et renvoie cette référence. Ne réserve rien, ne pousse pas et n’ouvre pas de PR. |
| `github_publish` | `source` et `target` sont les noms courts des branches. `commit` requis, SHA hexadécimal minuscule de 40 caractères, égal au HEAD local. `title` facultatif, non blanc, sur une ligne, au plus 200 caractères. `body` Markdown non blanc de 8 000 caractères maximum, ou `summary` et `checks` ensemble, chacun non blanc et limité à 4 000 caractères. `draft` booléen facultatif, défaut `false`. | Rafraîchit la cible, pousse le commit sans force sur la branche du ticket, ouvre ou actualise la PR et renvoie son URL. Une cible absente, invalide ou hors périmètre est refusée avant le push. Une nouvelle PR est en brouillon si `draft: true` ou si le mode revue est actif. Le titre omis est dérivé du ticket à la création et conservé sur une PR existante. |
| `github_publish` (déclaration) | `source`, `target`, `commit`, `pull_number` entier positif. | Vérifie la PR ouverte, les dépôts cible et de tête configurés, les branches, le ticket et le SHA via GitHub. Enregistre son identité et renvoie son URL sans écriture sur GitHub. Une tête issue d’un autre dépôt est refusée. |
| `github_review_feedback` | Objet vide `{}`. | Lecture seule sur GitHub. Renvoie le texte d’un objet JSON avec `pull_request: null` pour une première publication. Sinon `pull_request` (URL), `commit`, `publication_verified` (SHA cohérent avec le bloc de publication), `draft`, `reviews` (revues soumises), `comments`, `threads` (fils non résolus) et `ci` (état, URL du run et, si disponibles, diagnostics des jobs en échec). |
| `github_handoff` | `{"commit": "<sha>"}`. Mêmes contraintes de SHA et de HEAD que pour la publication. | Vérifie la publication de ce SHA, l’état de fusion et la réussite du workflow de CI configuré pour cette PR et ce SHA. Marque le brouillon prêt pour revue, retire le label de routage de l’issue ouverte et renvoie l’URL. L’issue reste ouverte. |

Les trois schémas refusent les propriétés supplémentaires. Codex reçoit
`success` et un élément de texte dans `contentItems` via l’app-server. Les
CLI Antigravity, Grok et Claude reçoivent `{"success": bool, "text": string}`
via `meloetta agent-tool` et le socket Unix de la tentative. Un échec renvoie
`success: false` avec un diagnostic. La fin de la tentative ferme l’accès
aux outils.

### Rejeu et limites

- La publication réutilise la PR de la branche du ticket et actualise son
  bloc Meloetta et, si demandé, son titre. Les notes hors du bloc sont
  préservées. Un nouvel appel avec le même SHA et le même contenu évite
  une mise à jour éditoriale inutile. Si la création échoue, le service
  recherche une éventuelle PR créée entre-temps. En mode revue, une PR
  fermée, fusionnée ou hors périmètre bloque la publication et la lecture
  des retours.
- Si le retrait du label échoue après mise en revue, rejouer `github_handoff`
  avec le même SHA. Le service vérifie à nouveau la PR et sa CI, saute la
  transition si la PR est déjà prête et considère un label déjà absent comme
  retiré dans cet état. Un brouillon dont le label a été retiré reste bloqué.
  En cas d’attente, le suivi automatique d’une publication vérifiée espace
  ses vérifications d’au moins 30 s. La remise réussie clôt les appels
  de la tentative.
- Le client de publication sérialise ses appels HTTP et applique son propre
  délai de quota. Il reconnaît aussi les réponses `403` ou `200` signalant une
  limite secondaire ou une détection d’abus dans leur corps. Le repli sans
  échéance fournie va de 60 s à 16 min selon les signaux consécutifs. Le
  transport CLI traite une requête à la fois, avec 128 Kio maximum par
  requête et 5 s pour la réception et pour l’envoi de la réponse, hors
  temps d’exécution de l’outil.
- La lecture GraphQL des retours suit des curseurs non vides et distincts,
  par pages de 50. La recherche d’un run de CI consulte au plus 100 résultats
  du workflow filtrés par événement, branche et SHA. Le relevé de jobs lit
  jusqu’à cinq pages de 100 et renvoie au plus trois jobs, avec un extrait
  nettoyé de 40 lignes et 4 Kio maximum par job. Un diagnostic de CI
  indisponible peut donner un résultat de revue partiel.

### Diagnostics des outils

Le préfixe situe l’opération. Lorsqu’il enveloppe une erreur du client GitHub,
classer d’abord le diagnostic interne selon le tableau précédent.
`GitHub returned HTTP {code}` suit la même règle que `GitHub read failed with HTTP {status}`.

| Forme publique | Catégorie stable | Message lisible |
| --- | --- | --- |
| `GitHub publication credential is missing` | `missing_tracker_secret` | Charge le jeton de publication dans l’environnement du service. |
| `GitHub publication requires a dedicated credential` / `invalid publication repository` / `invalid GitHub publication base branch` | `invalid_tracker_config` | Vérifie le jeton dédié, le dépôt et la branche de base. |
| `github_publish.branches requires valid sources and targets` | `invalid_tracker_config` | `sources` et `targets` ne sont pas vides. Chaque règle est un nom de branche valide ou un préfixe non vide terminé par une seule étoile. |
| `GitHub review requires a routing label and a CI workflow file` / `github_publish.blocked.label must be nonempty and single-line` / `github_publish.blocked.label must not match a routing label` | `invalid_tracker_config` | Renseigne un label de routage et un fichier de CI valides pour la revue, ou corrige le label distinct de blocage. |
| `request: …` / `workspace: …` / `push: …` / `fetch_base: …` / `publication channel: …` | `tracker_request` | Corrige l’appel ou son contexte. Une cible absente, invalide, hors périmètre ou différente de l’association enregistrée est refusée avant le push. `fetch_base` signale un échec de lecture Git ou un historique distant qui ne contient plus le commit observé. |
| `find_pr: no published pull request`, PR fermée ou fusionnée, brouillon requis ou label de routage absent | `tracker_status` | L’état GitHub ne permet pas l’opération demandée. Relis le statut de la PR et de l’issue. |
| `read_pr: GitHub is still computing mergeability` / `read_pr: merge conflict with …` et `ci: …` signalant une CI absente, active, de statut inconnu ou en échec | `tracker_status` | La fusion ou la CI n’a pas satisfait la condition de remise. Le texte indique la cause et le lien du run s’il est connu. |
| `feedback: invalid pagination cursor` / `feedback: invalid pagination state` | `tracker_pagination` | L’état de pagination GraphQL ou le curseur des retours est invalide. |
| `invalid GitHub response` / `invalid or unsuccessful GitHub GraphQL response`, ou diagnostics des étapes `destination`, `find_pr`, `create_pr`, `update_pr`, `read_pr`, `feedback`, `ready_pr`, `remove_label` ou `ci` signalant un corps, un dépôt, un état, un identifiant ou un SHA inattendu | `tracker_response` | La réponse ne correspond pas au résultat attendu pour le ticket, la destination ou le commit. |
| `remove_label: routing label is still present` | `tracker_status` | Le label a été conservé. Vérifie les droits et rejoue la remise avec le même SHA. |

Voir les [sources de lecture](../src/adapters/github.rs), de
[configuration](../src/workflow.rs), de [publication](../src/adapters/github/publish.rs)
et de [revue](../src/adapters/github/publish/review.rs).
