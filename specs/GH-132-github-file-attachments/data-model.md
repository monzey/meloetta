# Data Model — GH-132

## Attachment

Même structure que GH-126. Les valeurs de `media` et l’extension du nom s’élargissent. L’ordonnancement ignore toujours ce champ.

| Champ | Contrainte |
| --- | --- |
| `path` | Chemin relatif au workspace, vide si indisponible. Pas de `..`, pas de chemin absolu. Préfixe `.meloetta/attachments/` ou `.meloetta/review-attachments/`. |
| `alt` | Libellé assaini, au plus 300 caractères, sans caractères de contrôle. Pour un lien Markdown, c’est le texte du lien. |
| `filename` | `NN-slug.ext`, `NN` à partir de 01 sur toute la source, slug ASCII assaini d’au plus 40 caractères. Extension imposée par le contenu : `png`, `jpg`, `webp`, `svg`, `pdf`, `txt`, `log`, `md`, `json`, `yaml`, `yml`, `toml`, `csv`, `diff`, `patch`. Vide d’extension utile : `bin` seulement pour une pièce indisponible sans type reconnu. |
| `status` | `available` ou `unavailable`. |
| `media` | `png`, `jpeg`, `webp`, `svg`, `pdf`, `txt`, `log`, `md`, `json`, `yaml`, `yml`, `toml`, `csv`, `diff`, `patch`, ou vide si le contenu n’a pas été reconnu. |
| `reason` | Vide si disponible. Sinon : `host_rejected`, `redirect_rejected`, `too_large`, `invalid_format`, `timeout`, `request_failed`, `http_status`, `unresolved`, `limit`, `cancelled`, `exclude_failed`. |

Le slug vide devient `image` pour une image et `file` pour un PDF ou un texte.

## Source

- **Ticket** : corps, puis commentaires d’issue dans l’ordre de l’API. Un seul budget de 8 téléchargements et 16 entrées. Dossier `.meloetta/attachments/`.
- **Revue** : textes déjà chargés des revues, commentaires et fils, plus leur HTML éventuel. Budget distinct. Dossier `.meloetta/review-attachments/`.

## Référence autorisée

| Classe | URL initiale | Premier saut |
| --- | --- | --- |
| Asset image | `github.com/user-attachments/assets/{id}` | sans jeton, après résolution HTML éventuelle |
| Fichier | `github.com/user-attachments/files/{id}/{nom}` | avec jeton |
| Release | `github.com/{owner}/{repo}/releases/download/{tag}/{fichier}` du même dépôt | avec jeton |
| Asset d’API | `api.github.com/repos/{owner}/{repo}/releases/assets/{id}` numérique, sans query, du même dépôt | avec jeton et `Accept: application/octet-stream` |
| Brut réécrit | `github.com/{owner}/{repo}/blob/{ref}/{chemin}?raw=true` ou `/raw/{ref}/{chemin}` | réécrit vers `raw.githubusercontent.com` du même dépôt, avec jeton |
| Brut direct | `raw.githubusercontent.com/{owner}/{repo}/…` du même dépôt | avec jeton |
| Image directe | `user-images.githubusercontent.com` ou `private-user-images.githubusercontent.com` | sans jeton |

HTTPS, sans port explicite, sans userinfo, sans segment `.` ou `..`. Toute autre URL initiale est refusée.

Après redirection, les mêmes hôtes restent admissibles, plus `objects.githubusercontent.com` et `release-assets.githubusercontent.com`, toujours sans jeton.

## Règles de transition

1. Référence extraite hors bloc de code, hors code en ligne et hors commentaire HTML.
2. Lien Markdown hors liste : ignoré. Image hors liste : `host_rejected` sans réseau.
3. Lien brut du dépôt : réécriture vers `raw.githubusercontent.com` avant l’échange.
4. Asset `user-attachments/assets` : résolution HTML du corps ou du commentaire, puis URL signée sur la liste, sans jeton.
5. Téléchargement borné. Jeton seulement sur le premier saut des classes qui l’exigent.
6. Contenu reconnu ou `invalid_format`.
7. Écriture atomique et ligne `.meloetta/` dans `.git/info/exclude`.

Une étape en échec produit `unavailable` et passe à la pièce suivante. L’échec de la liste de commentaires ne produit pas d’entrée supplémentaire et ne retire pas les pièces du corps.
