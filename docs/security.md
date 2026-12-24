# Posture de confiance et de sécurité

Meloetta est conçu pour un service headless dans un environnement administré
par un opérateur de confiance. Le workflow et ses hooks shell s’exécutent sous
le compte du service et doivent être maîtrisés. Le contenu des tickets, des
revues et des dépôts peut provenir de tiers. Les limites d’accès dépendent du
sandbox effectif de l’agent et des permissions du compte ou de son environnement
d’exécution. [Symphony §10.5](../SPEC.md#105-approval-tool-calls-and-user-input-policy) ·
[Symphony §15](../SPEC.md#15-security-and-operational-safety)

## Espaces de travail et secrets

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
le [périmètre du ticket](github-adapter-profile.md#outils-natifs).

## Pièces jointes

Lors de la préparation d’une tentative, Meloetta télécharge les pièces du corps
et des commentaires de l’issue (`github` et `github_project`) dans
`.meloetta/attachments/`. `github_review_feedback` fait de même pour les revues,
commentaires et fils non résolus, dans `.meloetta/review-attachments/`. Le
dossier `.meloetta/` est ajouté à `.git/info/exclude` : `git status` et `git add`
ne le prennent pas. Les sources autorisées sont les assets et fichiers
`user-attachments`, les releases et le contenu brut du même dépôt, ainsi que
les hôtes d’images GitHub. `objects.githubusercontent.com` et
`release-assets.githubusercontent.com` ne sont suivis qu’après redirection. Les
URL hors de cette liste, les redirections vers un hôte non autorisé, les
fichiers de plus de 5 Mio, les exécutables, les archives et les binaires
inconnus sont ignorés. PNG, JPEG, WebP, SVG sain, PDF (`%PDF-`) et textes UTF-8
sans octet nul (`.html`, `.htm`, `.txt`, `.log`, `.md`, `.json`, `.yaml`, `.yml`, `.toml`,
`.csv`, `.diff`, `.patch`) sont acceptés. Le jeton reste côté hôte : il
n’est pas envoyé vers une URL signée ni après une redirection. Une pièce
indisponible n’empêche pas la tentative. Le prompt peut citer
`issue.attachments`. Codex ajoute les fichiers PNG, JPEG et WebP disponibles en
`localImage` au premier tour ; les SVG, PDF et textes restent des fichiers à
ouvrir.

Le HTML est conservé comme texte non fiable, sans rendu ni exécution.
À la préparation uniquement, les deux adaptateurs lisent aussi les corps
des artifacts d’issue `embedded_html`, `generic` et `plan` via le jeton hôte
(`Issues: Read`). Ils partagent les plafonds de 8 téléchargements et 16 entrées,
la limite de 5 Mio par pièce et les contrôles du texte. Les noms sont assainis
et indexés sous `.meloetta/attachments/`, sans suivi de lien symbolique.
Aucune URL d’artifact n’est ouverte. Les types inconnus et `link` sont ignorés.

## Approbations, sandbox et demandes interactives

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

## Configuration Codex

Le bloc optionnel `codex` accepte les champs de Symphony (§5.3.6 et §6.4).
La commande par défaut est `codex app-server`. Les délais par défaut sont de
`5000` ms pour `read_timeout_ms`, `3600000` ms pour `turn_timeout_ms` et
`300000` ms pour `stall_timeout_ms`.

Le champ optionnel `codex.model` choisit le modèle à l’ouverture du fil
(`thread/start`) pour toute la session. Par exemple, ajoute `model: gpt-5.4`
sous `codex`. La valeur doit être une chaîne qui contient au moins un
caractère autre qu’un blanc. Si le champ est omis ou vaut `null`, Codex
résout son modèle par défaut à partir de sa configuration locale.

Pour régler le raisonnement indépendamment du modèle, ajoute par exemple
`reasoning_effort: medium` sous `codex`. Meloetta transmet `effort` à chaque
`turn/start` de la session. Si `codex.reasoning_effort` est omis ou vaut
`null`, la requête laisse Codex choisir son niveau. La valeur doit être une
chaîne non vide sur une ligne, dont les espaces périphériques sont retirés.
Un rechargement valide prend effet à la prochaine tentative.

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

## Durcissement en production

- Exécute le service sous un utilisateur OS dédié, limite les permissions
  de la racine des workspaces et applique une isolation OS, conteneur ou VM
  adaptée aux données traitées et aux accès réseau nécessaires.
- Utilise des jetons distincts, limités au dépôt et aux permissions requises
  pour la lecture et, si elle est activée, la publication ou la revue.
  Pour les CLI, autorise précisément les commandes nécessaires au workflow.
- Réserve les labels de `tracker.required_labels` aux issues dont le routage
  a été approuvé. Configure un
  [plafond d’échecs consécutifs](operations.md#plafond-déchecs-consécutifs) adapté à la
  charge du service et aux quotas des agents.

## Compatibilité Symphony et restrictions volontaires du profil Meloetta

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
