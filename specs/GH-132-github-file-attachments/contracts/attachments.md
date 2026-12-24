# Contract — Pièces jointes locales

## Préparation d’une tentative

Appel uniquement après un workspace prêt, jamais depuis `issues_by_states` ni `refresh`.

Entrée : corps du ticket, commentaires d’issue (au plus trois pages), dépôt, numéro, jeton hôte, racine API.

Sortie : liste `attachments` dans l’ordre corps puis commentaires. Le prompt Liquid expose `issue.attachments[]` avec `path`, `alt`, `filename`, `status`, `media`, `reason`.

Échec d’une pièce : entrée `unavailable`, tentative poursuivie. Échec de lecture des commentaires : journal `attachment_unavailable`, corps quand même traité. Échec du workspace : pas de téléchargement.

## Hôtes

| Hôte | Chemin | Jeton au premier saut |
| --- | --- | --- |
| `github.com` | `/user-attachments/assets/{id}` | non |
| `github.com` | `/user-attachments/files/{id}/{nom}` | oui, retiré si redirection |
| `github.com` | `/{owner}/{repo}/releases/download/{tag}/{fichier}` du même dépôt | oui, retiré si redirection |
| `github.com` | `/{owner}/{repo}/blob/…?raw=true` ou `/{owner}/{repo}/raw/…` du même dépôt | réécrit vers la ligne suivante |
| `api.github.com` | `/repos/{owner}/{repo}/releases/assets/{id}` numérique, sans query | oui, en-tête `Accept: application/octet-stream`, retiré si redirection |
| `raw.githubusercontent.com` | `/{owner}/{repo}/…` du même dépôt | oui, retiré si redirection |
| `user-images.githubusercontent.com` | au moins un segment, sans `..` | non |
| `private-user-images.githubusercontent.com` | au moins un segment, sans `..` | non |
| `objects.githubusercontent.com` | redirection seulement | non |
| `release-assets.githubusercontent.com` | redirection seulement | non |

HTTPS, port 443 implicite, sans userinfo. Toute autre URL ou redirection est `host_rejected` ou `redirect_rejected`. Au plus 3 redirections, 8 téléchargements, 16 entrées, 5 Mio et 10 s.

## Commentaires d’issue

- `GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100` avec `Accept: application/vnd.github.html+json`.
- Pages suivantes via le lien `rel="next"`, au plus trois pages, même origine API.
- Chaque élément fournit `body` et, s’il est présent, `body_html` pour résoudre les assets privés de ce commentaire.
- Un corps déjà riche de 16 références n’ouvre pas cette lecture.

L’URL signée retenue doit contenir l’identifiant d’asset et rester sur la liste blanche. Elle n’est pas recopiée dans le prompt ni dans le résultat d’outil.

## Contenu

| Type | Reconnaissance |
| --- | --- |
| PNG, JPEG, WebP | Signature binaire existante |
| SVG | Document bien formé de racine `svg`, sans `<!DOCTYPE>` ni `<!ENTITY>` |
| PDF | Octets initiaux `%PDF-` |
| Texte | Extension autorisée et UTF-8 sans octet nul |

L’extension texte est le dernier segment de l’URL, sinon le libellé du lien. Les signatures d’image et de PDF priment.

## Codex `turn/start` (tour 1)

Le texte du prompt reste le premier élément `input`. Chaque raster `available` dont `media` est `png`, `jpeg` ou `webp` ajoute `{"type":"localImage","path":"<chemin absolu sous le workspace>"}`. SVG, PDF et textes n’y figurent pas. Les tours suivants ne répètent pas ces images.

## `github_review_feedback`

Le JSON existant est conservé. Les mêmes hôtes et formats s’appliquent. Chaque revue, commentaire ou message de fil qui cite une pièce retenue gagne `attachments`. `bodyHTML` n’est pas renvoyé à l’agent. Une pièce en échec n’empêche pas le reste du retour. Sans pull request, pas de téléchargement.

## Git

`.git/info/exclude` contient la ligne `.meloetta/` si elle n’y est pas déjà. Les noms de fichiers sont déterministes pour un même texte et un même contenu reconnu.
