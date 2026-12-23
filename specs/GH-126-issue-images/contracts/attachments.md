# Contract — Images locales

## Préparation d’une tentative

Appel uniquement après un workspace prêt, jamais depuis `issues_by_states` ni `refresh`.

Entrée : corps du ticket, dépôt, numéro, jeton hôte, racine API.

Sortie : liste `attachments` dans l’ordre du texte. Le prompt Liquid re-rendu expose `issue.attachments[]` avec `path`, `alt`, `filename`, `status`, `media`, `reason`.

Échec d’une image : entrée `unavailable`, tentative poursuivie. Échec du workspace : pas de téléchargement.

## Hôtes

| Hôte | Chemin | Jeton au premier saut |
| --- | --- | --- |
| `github.com` | `/user-attachments/assets/{id}` | non |
| `user-images.githubusercontent.com` | au moins un segment, sans `..` | non |
| `private-user-images.githubusercontent.com` | au moins un segment, sans `..` | non |
| `raw.githubusercontent.com` | `/{owner}/{repo}/…` du même dépôt | oui, retiré si redirection |

HTTPS, port 443 implicite, sans userinfo. Toute autre URL ou redirection est `host_rejected` ou `redirect_rejected`.

## Rendu privé

- REST : `GET /repos/{owner}/{repo}/issues/{number}` avec `Accept: application/vnd.github.html+json`, champ `body_html`. Pas de suivi de redirection.
- GraphQL : `repository { issue { bodyHTML } }` sur l’endpoint configuré, hors pagination du projet.

L’URL signée retenue doit contenir l’identifiant d’asset et rester sur la liste blanche. Elle n’est pas recopiée dans le prompt ni dans le résultat d’outil.

## Codex `turn/start` (tour 1)

Le texte du prompt reste le premier élément `input`. Chaque raster `available` du ticket ajoute `{"type":"localImage","path":"<chemin absolu sous le workspace>"}`. Les SVG n’y figurent pas. Les tours suivants ne répètent pas ces images.

## `github_review_feedback`

Le JSON existant est conservé. Chaque revue, commentaire ou message de fil qui cite une image gagne `attachments` (même forme que le ticket). `bodyHTML` n’est pas renvoyé à l’agent. Une image en échec n’empêche pas le reste du retour. Sans pull request, pas de téléchargement.

## Git

`.git/info/exclude` contient la ligne `.meloetta/` si elle n’y est pas déjà. Les noms de fichiers sont déterministes pour un même texte et un même contenu reconnu.
