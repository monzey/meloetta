# Data Model — GH-126

## Attachment

Extension du ticket normalisé, absente du cœur §4.1.1 et ignorée par l’ordonnancement.

| Champ | Contrainte |
| --- | --- |
| `path` | Chemin relatif au workspace, vide si indisponible. Pas de `..`, pas de chemin absolu. Préfixe `.meloetta/attachments/` ou `.meloetta/review-attachments/`. |
| `alt` | Texte alternatif assaini, au plus 300 caractères, sans caractères de contrôle. |
| `filename` | `NN-slug.ext`, `NN` à partir de 01, slug ASCII assaini d’au plus 40 caractères, extension imposée par le contenu (`png`, `jpg`, `webp`, `svg`). |
| `status` | `available` ou `unavailable`. |
| `media` | `png`, `jpeg`, `webp`, `svg`, ou vide si le contenu n’a pas été reconnu. |
| `reason` | Vide si disponible. Sinon un motif court : `host_rejected`, `redirect_rejected`, `too_large`, `invalid_format`, `timeout`, `request_failed`, `http_status`, `unresolved`, `limit`, `cancelled`, `exclude_failed`. |

Le ticket porte `attachments: Vec<Attachment>`, vide tant que la tentative n’est pas préparée. Le polling ne le remplit pas.

## Source d’images

- **Ticket** : corps Markdown/HTML, dépôt `owner/name`, numéro d’issue. Dossier `.meloetta/attachments/`.
- **Revue** : textes des revues, commentaires et fils non résolus déjà chargés, plus leur HTML éventuel. Dossier `.meloetta/review-attachments/`. Budget partagé de 8 téléchargements pour tout le retour.

## Règles de transition

1. Référence extraite hors bloc de code.
2. Hôte classé ou `host_rejected` sans réseau.
3. Asset `user-attachments` : résolution HTML puis URL signée, sinon tentative directe sans jeton.
4. Téléchargement borné, sans jeton si redirection ou hôte signé.
5. Contenu reconnu ou `invalid_format`.
6. Écriture atomique et ligne `.meloetta/` dans `.git/info/exclude`.

Une étape en échec produit `unavailable` et passe à l’image suivante.
