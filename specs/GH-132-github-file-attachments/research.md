# Research — GH-132

## Décision : réutiliser le téléchargeur d’images

- **Decision**: Étendre `attachments.rs` plutôt que créer un second pipeline.
- **Rationale**: Les plafonds, l’exclusion Git, les motifs d’échec et le budget de revue existent déjà. Les nouveaux schémas sont une classification d’URL et une validation de contenu supplémentaires.
- **Alternatives considered**: Un module parallèle pour les fichiers non image dupliquerait la politique de redirection et risquerait d’envoyer le jeton deux fois.

## Décision : normaliser les liens bruts avant l’échange

- **Decision**: `github.com/<owner>/<repo>/blob/<ref>/<chemin>?raw=true` et `github.com/<owner>/<repo>/raw/<ref>/<chemin>` sont réécrits en `https://raw.githubusercontent.com/<owner>/<repo>/<ref>/<chemin>` avant la requête. Le premier saut vers cet hôte porte le jeton. Tout saut suivant ne le porte pas.
- **Rationale**: Un dépôt privé exige le jeton sur `raw.githubusercontent.com`. Suivre la redirection GitHub puis refuser le jeton au saut suivant échouerait pour ce dépôt. La normalisation respecte « normalisés ou suivis » et la règle « pas de jeton après redirection ».
- **Alternatives considered**: Suivre la redirection depuis `github.com` et renvoyer le jeton à `raw.githubusercontent.com` violerait l’interdiction d’envoyer le jeton après redirection.

## Décision : authentifier le premier saut des releases et des fichiers

- **Decision**: Le jeton part sur le premier saut vers l’URL de release du même dépôt, l’URL `api.github.com/.../releases/assets/<id>` et `github.com/user-attachments/files/<id>/<nom>`. L’asset d’API est demandé avec `Accept: application/octet-stream`. Les redirections vers `objects.githubusercontent.com` et `release-assets.githubusercontent.com` sont suivies sans jeton. Ces deux hôtes sont refusés comme URL initiale.
- **Rationale**: GitHub répond à l’asset d’API par une redirection signée seulement si le corps binaire est demandé. Le domaine signé authentifie la requête par l’URL, pas par le jeton. Les assets `user-attachments/assets` conservent la résolution HTML existante, sans jeton sur `github.com`.
- **Alternatives considered**: Envoyer le jeton sur le domaine signé le ferait sortir du périmètre de l’API. Accepter ces hôtes comme URL initiale ouvrirait un téléchargement hors du dépôt.

## Décision : liens Markdown filtrés, images inchangées

- **Decision**: Un lien `[nom](url)` n’est enregistré que si l’URL est déjà autorisée. Une image `![](url)` ou `<img>` hors liste reste une entrée `host_rejected`, comme aujourd’hui.
- **Rationale**: Les issues citent beaucoup de liens GitHub ordinaires. Les compter épuiserait le plafond de 16 entrées. Le comportement des images hors liste est un contrat déjà testé.
- **Alternatives considered**: Compter chaque lien Markdown refusait des pièces utiles dès qu’un ticket contient une dizaine de liens.

## Décision : contenu d’abord, extension ensuite

- **Decision**: PNG, JPEG, WebP, PDF (`%PDF-` en tête) et SVG sain sont reconnus par le contenu. Les textes le sont seulement si l’extension du nom d’URL, sinon celle du libellé, est autorisée, et si les octets sont de l’UTF-8 sans octet nul. Le plafond reste 5 Mio.
- **Rationale**: Le type annoncé par le serveur n’est pas fiable. Un PDF renommé reste un PDF. Un binaire avec des octets nuls ne passe pas pour du texte.
- **Alternatives considered**: Se fier à `Content-Type` accepterait un exécutable étiqueté `text/plain`.

## Décision : commentaires après le corps, trois pages

- **Decision**: `GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100` avec `Accept: application/vnd.github.html+json`, au plus trois pages, uniquement dans `materialize_attachments`. Le HTML de chaque commentaire résout ses assets privés. L’échec de cette lecture journalise `attachment_unavailable` et laisse le corps continuer. Si le corps contient déjà 16 références, les commentaires ne sont pas demandés.
- **Rationale**: Le corps et les commentaires partagent le plafond. Trois pages bornent le temps de préparation (timeout 10 s par requête) sans ouvrir de socket de test. Le média HTML fournit `body_html` pour les assets privés.
- **Alternatives considered**: Paginer sans borne permettrait à un fil très long de retarder chaque tentative. Lire les commentaires pendant le polling contredirait §11.

## Décision : Codex inchangé

- **Decision**: `media` vaut `pdf` ou l’extension texte (`txt`, `log`, `md`, `json`, `yaml`, `yml`, `toml`, `csv`, `diff`, `patch`). Le filtre Codex `png|jpeg|webp` exclut donc ces fichiers sans changement de règle.
- **Rationale**: Le contrat du premier tour est déjà testé. Étendre `localImage` aux PDF ou aux textes sortirait du ticket.
- **Alternatives considered**: Injecter les PDF comme documents n’est pas un canal Codex supporté ici.
