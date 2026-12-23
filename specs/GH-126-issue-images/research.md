# Research — GH-126

## Décision : télécharger après la préparation du workspace et re-rendre le prompt

- **Décision** : `workspace.prepare` reste dans la tâche détachée. Les images sont écrites ensuite, puis un `PromptRenderer` rejoue le template Liquid. Le futur de l’agent lit ce prompt via un `Arc` avant d’être interrogé.
- **Rationale** : Le rendu actuel précède le clone. Les chemins doivent exister avant le processus agent et figurer dans `issue.attachments`.
- **Alternatives considered** : Télécharger dans le polling (consomme le quota). Rendre le prompt avant le clone (les fichiers n’existent pas encore). Ajouter seulement un suffixe hors Liquid (les templates personnalisés ne verraient pas le champ).

## Décision : HTML signé seulement pour `user-attachments`

- **Décision** : REST `Accept: application/vnd.github.html+json` et champ `body_html` pour `github`. GraphQL `issue.bodyHTML` pour `github_project`, dans une requête dédiée à la préparation, pas dans la pagination du tableau. L’identifiant d’asset doit apparaître dans l’URL signée retenue.
- **Rationale** : Un bearer sur `github.com/user-attachments/assets/...` ne suffit pas pour un dépôt privé. L’URL `private-user-images.githubusercontent.com` est temporaire et ne doit pas recevoir `Authorization`.
- **Alternatives considered** : Envoyer le bearer puis suivre les redirections (fuite possible). Toujours demander le HTML de chaque ticket listé (quota).

## Décision : validation locale sans nouvelle crate

- **Décision** : Signatures PNG (`89 50 4E 47 0D 0A 1A 0A`), JPEG (`FF D8 FF`) et WebP (`RIFF` + `WEBP`). SVG : UTF-8, racine `svg`, balises équilibrées, rejet de `<!DOCTYPE`, `<!ENTITY>` et de toute déclaration `<!` hors commentaire ou CDATA. Pas de `quick-xml`.
- **Rationale** : La constitution demande de justifier toute dépendance structurante. Le volume est borné à 5 Mio.
- **Alternatives considered** : `quick-xml` ou `image`. Plus robustes, mais nouvelle surface Cargo et Nix pour un contrôle borné.

## Décision : jeton uniquement au premier saut utile

- **Décision** : `Authorization` seulement vers l’API configurée (HTML ou GraphQL) et, au premier saut, vers `raw.githubusercontent.com` du même dépôt. Jamais après une redirection. Jamais vers `private-user-images.githubusercontent.com` ni `user-images.githubusercontent.com`. Client `reqwest` sans redirection automatique, au plus 3 sauts recréés à la main.
- **Rationale** : Posture §10.5 et §15 : le jeton reste sur l’hôte. Les URL signées portent déjà leur capacité dans la query, qui n’est pas journalisée.
- **Alternatives considered** : Politique de redirection par défaut de reqwest (transmettrait les en-têtes selon la version). Interdire aussi `raw.githubusercontent.com` (les images du dépôt privé resteraient inaccessibles).

## Décision : exclusion Git locale

- **Décision** : Ajouter la ligne `.meloetta/` dans `.git/info/exclude` du clone, sans `.gitignore` versionné.
- **Rationale** : `git status` et `git add .` ignorent le dossier sans proposer un fichier à committer. Un `.gitignore` dans le dossier serait lui-même ajoutable.
- **Alternatives considered** : `info/exclude` global de l’opérateur (non garanti dans le clone). `skip-worktree` (inadapté à des fichiers neufs).

## Décision : plafonds fixes

- **Décision** : 8 images téléchargées par source, 16 descriptions individuelles, 5 Mio, 10 s, actif sans clé de workflow.
- **Rationale** : Le ticket demande l’activation par défaut et des garde-fous. Une clé nouvelle élargirait la configuration sans demande d’extinction.
- **Alternatives considered** : Rendre les plafonds configurables. Reporté : aucun besoin d’opérateur n’est décrit.
