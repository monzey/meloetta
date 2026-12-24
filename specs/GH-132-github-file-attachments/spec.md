# Feature Specification: Pièces jointes GitHub étendues — GH-132

**Feature Branch**: `GH-132-github-file-attachments`

**Created**: 2026-12-23

**Status**: Draft

**Input**: User description: "Étendre la récupération des pièces jointes GitHub (release assets, liens du dépôt, commentaires et fichiers texte/PDF)"

Symphony §§11, 11.5 et 15, en continuité de §§3.1, 4.1.1, 10.5 et 12. Les pièces jointes ne font pas partie du cœur textuel de l’issue (§4.1.1). Leur matérialisation reste une extension d’adaptateur (§11.2, §11.5) : le jeton reste sur l’hôte (§15.3) et le contenu tiers est traité comme non fiable (§15.5). Le prompt (§12) n’expose ensuite que des fichiers locaux.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Joindre un fichier sans commit binaire (Priority: P1)

Un agent qui prépare un ticket via les outils GitHub dépose une capture ou un fichier sans l’ajouter à l’historique Git. Il le publie comme asset de release du même dépôt, comme lien brut du même dépôt, ou comme fichier GitHub `user-attachments/files`, puis le cite dans l’issue. À la préparation de la tentative, le fichier accepté est local.

**Why this priority**: GitHub n’offre pas d’envoi vers `user-attachments/assets` utilisable par `gh`. Sans ces sources, l’agent ne peut pas transmettre de fichier à la tentative suivante.

**Independent Test**: Un corps d’issue qui cite un asset de release, un lien `blob?raw=true` ou `raw`, et un fichier `user-attachments/files` produit un fichier local par pièce acceptée, y compris lorsque le dépôt est privé.

**Acceptance Scenarios**:

1. **Given** un ticket `github` ou `github_project` qui cite `https://github.com/<owner>/<repo>/releases/download/<tag>/<fichier>` ou `https://api.github.com/repos/<owner>/<repo>/releases/assets/<id>` du même dépôt, **When** une tentative est préparée, **Then** le fichier accepté est déposé localement. Le premier échange est authentifié côté hôte. La redirection signée vers `objects.githubusercontent.com` ou `release-assets.githubusercontent.com` est suivie sans jeton.
2. **Given** un lien `https://github.com/<owner>/<repo>/blob/<ref>/<chemin>?raw=true` ou `https://github.com/<owner>/<repo>/raw/<ref>/<chemin>` du même dépôt, **When** la tentative est préparée, **Then** la cible est le contenu brut du même dépôt et le jeton n’est pas envoyé après une redirection.
3. **Given** un lien Markdown `[nom](https://github.com/user-attachments/files/<id>/<nom>)`, **When** la tentative est préparée, **Then** ce fichier est traité comme une pièce jointe. Un lien Markdown vers un hôte non autorisé n’est pas téléchargé et ne consomme pas le plafond.
4. **Given** le listage ou le rafraîchissement des tickets, **When** Meloetta n’a pas encore préparé de tentative, **Then** aucun de ces fichiers n’est téléchargé.

---

### User Story 2 - Accepter PDF et texte, refuser les binaires (Priority: P1)

L’opérateur et l’agent retrouvent les images déjà supportées, plus les PDF et les fichiers texte utiles. Un exécutable, une archive ou un binaire inconnu ne devient pas un fichier local.

**Why this priority**: Les journaux, diffs et notes sont le complément naturel des captures, et le contenu tiers ne doit pas introduire un binaire non reconnu.

**Independent Test**: Pour un même plafond de taille, un PDF reconnu par sa signature et un texte UTF-8 d’extension autorisée sont disponibles ; un exécutable, une archive ou un octet nul est indisponible avec le motif de format, sans interrompre la tentative.

**Acceptance Scenarios**:

1. **Given** des images PNG, JPEG, WebP ou SVG sain déjà acceptées, **When** la tentative est préparée, **Then** elles restent disponibles comme aujourd’hui.
2. **Given** un fichier dont le contenu commence par `%PDF-`, **When** il est téléchargé, **Then** il est accepté comme PDF, quelle que soit l’extension annoncée.
3. **Given** un fichier `.txt`, `.log`, `.md`, `.json`, `.yaml`, `.yml`, `.toml`, `.csv`, `.diff` ou `.patch` en UTF-8 sans octet nul, dans la limite de taille, **When** il est téléchargé, **Then** il est accepté. L’extension est celle du nom de fichier de l’URL, à défaut celle du libellé du lien.
4. **Given** un exécutable, une archive ou un binaire qui n’est ni une image acceptée, ni un PDF, ni un texte autorisé, **When** il est rencontré, **Then** il est indisponible pour format invalide et la tentative continue.

---

### User Story 3 - Lire aussi les commentaires de l’issue (Priority: P1)

Les pièces jointes ajoutées dans les commentaires de l’issue, et pas seulement dans le corps, sont matérialisées au même moment et partagent les mêmes plafonds.

**Why this priority**: Un agent dépose souvent le fichier dans un commentaire de suivi plutôt que dans la description initiale.

**Independent Test**: Un commentaire qui cite un fichier accepté produit une entrée locale numérotée après celles du corps. Au-delà du plafond commun, les entrées suivantes sont indisponibles sans téléchargement supplémentaire. Un échec de lecture des commentaires laisse les pièces du corps disponibles.

**Acceptance Scenarios**:

1. **Given** un corps et des commentaires qui citent des pièces autorisées, **When** la tentative est préparée, **Then** les deux origines sont parcourues dans cet ordre et partagent le plafond de téléchargements et le plafond d’entrées rapportées.
2. **Given** une lecture de commentaires impossible, **When** la tentative est préparée, **Then** les pièces du corps restent traitées et la tentative n’échoue pas.
3. **Given** un asset privé cité dans un commentaire dont le rendu HTML est disponible, **When** la tentative est préparée, **Then** l’URL signée de ce commentaire est utilisée, sans exposer le jeton ni cette URL à l’agent.

---

### User Story 4 - Montrer les fichiers sans élargir l’injection Codex (Priority: P1)

Tous les agents voient les pièces du ticket dans le prompt. Codex ne reçoit en image locale que les raster déjà prévus. SVG, PDF et texte restent des fichiers à ouvrir.

**Why this priority**: Le contrat Codex actuel ne sait injecter que des images raster. Les autres fichiers doivent être cités, pas forcés dans ce canal.

**Independent Test**: Le prompt nomme chaque pièce retenue, avec chemin, libellé, nom, type et disponibilité. Le premier tour Codex contient les PNG, JPEG et WebP disponibles, et aucune entrée image pour un SVG, un PDF ou un texte.

**Acceptance Scenarios**:

1. **Given** des pièces acceptées et une pièce refusée, **When** le workflow est rendu, **Then** `issue.attachments` décrit chacune et distingue les fichiers utilisables des pièces indisponibles.
2. **Given** un PDF, un texte et un SVG disponibles, **When** Codex démarre son premier tour, **Then** ils ne sont pas fournis comme images locales.
3. **Given** un PNG, JPEG ou WebP disponible, **When** Codex démarre son premier tour, **Then** cette image lui est fournie comme image locale, au premier tour seulement.

---

### User Story 5 - Conserver les garde-fous sur les revues (Priority: P2)

Les retours de revue continuent d’être téléchargés seulement à la lecture de l’outil de revue, avec les mêmes hôtes, formats et plafonds, dans leur dossier distinct.

**Why this priority**: Les nouveaux schémas ne doivent pas ouvrir un téléchargement pendant le polling, ni un hôte hors liste, y compris pour une revue.

**Independent Test**: Un commentaire de revue qui cite un PDF de release du même dépôt produit un fichier local de revue. Une redirection vers un hôte inconnu reste refusée sans jeton.

**Acceptance Scenarios**:

1. **Given** un retour de revue qui cite une source et un format désormais acceptés, **When** l’agent demande les retours, **Then** le fichier accepté est associé au commentaire, dans le dossier de revue.
2. **Given** une URL ou une redirection hors liste, **When** le retour est préparé, **Then** la pièce est indisponible, le jeton n’est pas transmis, et le reste du retour reste lisible.

### Edge Cases

- Un ticket sans pièce jointe ne déclenche aucun téléchargement de fichier et ne change pas le prompt au-delà de la liste vide.
- Une pièce échoue (délai, statut HTTP, URL expirée, format refusé) pendant que les autres sont enregistrées.
- Plus de pièces que le plafond : les premières sont traitées, les suivantes sont signalées indisponibles. Au-delà du nombre d’entrées rapportées, les suivantes ne sont plus décrites une à une.
- Un lien d’un autre dépôt, un `blob` sans `raw=true`, ou une URL initiale vers le domaine de redirection signée est refusé sans téléchargement.
- Un asset privé de release redirige vers un domaine signé : le jeton du premier saut n’est pas répété, et il n’apparaît pas dans l’URL demandée ensuite.
- Les commentaires au-delà de trois pages de cent ne sont pas lus. Si le corps contient déjà 16 références, ils ne sont pas demandés. Les pièces déjà retenues restent disponibles.
- Le même ticket est repris : les noms de fichiers restent déterministes et le dossier dédié reste ignoré par Git.
- Une pièce citée dans un bloc de code ou un commentaire HTML n’est pas matérialisée.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le système MUST télécharger les pièces jointes d’un ticket `github` ou `github_project` uniquement pendant la préparation d’une tentative, et celles d’une revue uniquement pendant la lecture des retours. Le listage et le rafraîchissement MUST NOT télécharger de fichier.
- **FR-002**: Le système MUST reconnaître les images Markdown et HTML déjà supportées, ainsi que les liens Markdown vers une source autorisée. Un lien Markdown vers une source non autorisée MUST NOT être téléchargé ni compté dans le plafond.
- **FR-003**: Le système MUST accepter les assets de release du même dépôt, les URL d’asset d’API du même dépôt, les liens bruts du même dépôt (`blob` avec `raw=true`, chemin `raw`, et `raw.githubusercontent.com`), et les fichiers `user-attachments/files`.
- **FR-004**: Pour un asset de release privé, le système MUST authentifier le premier échange côté hôte, suivre au plus trois redirections, et MUST NOT envoyer le jeton après une redirection ni vers `objects.githubusercontent.com` ou `release-assets.githubusercontent.com`. Ces deux hôtes ne sont autorisés qu’en cible de redirection.
- **FR-005**: Le système MUST normaliser ou suivre les liens bruts GitHub du même dépôt vers le contenu brut de ce dépôt, et MUST NOT envoyer le jeton après une redirection.
- **FR-006**: Le système MUST continuer d’accepter PNG, JPEG, WebP et SVG sain par inspection du contenu, MUST accepter un PDF dont le contenu commence par `%PDF-`, et MUST accepter les textes d’extensions `.txt`, `.log`, `.md`, `.json`, `.yaml`, `.yml`, `.toml`, `.csv`, `.diff` et `.patch` lorsqu’ils sont de l’UTF-8 sans octet nul.
- **FR-007**: Le système MUST refuser les exécutables, archives et binaires inconnus avec un motif de format invalide, sans faire échouer la tentative.
- **FR-008**: Le système MUST borner chaque source à 8 téléchargements et 16 entrées rapportées, chaque fichier à 5 Mio et chaque échange à 10 secondes. Le corps de l’issue et ses commentaires partagent une seule source. Un retour de revue reste une source distincte. Le comportement est actif sans réglage supplémentaire.
- **FR-009**: Le système MUST lire les commentaires de l’issue à la préparation d’une tentative, dans l’ordre, après le corps. Une lecture impossible MUST NOT empêcher le traitement du corps ni la tentative. La lecture est bornée à trois pages de cent commentaires. Si le corps contient déjà 16 références, les commentaires ne sont pas demandés.
- **FR-010**: Le système MUST déposer chaque fichier accepté dans `.meloetta/attachments/` pour le ticket et `.meloetta/review-attachments/` pour la revue, sous un nom déterministe et assaini, et MUST faire ignorer `.meloetta/` par Git.
- **FR-011**: Le système MUST exposer chaque pièce du ticket dans le contexte de rendu (chemin, libellé, nom de fichier, type, disponibilité, motif) pour tous les agents.
- **FR-012**: Le système MUST fournir à Codex, au premier tour seulement, les PNG, JPEG et WebP disponibles du ticket comme images locales, et MUST laisser les SVG, PDF et textes en fichiers locaux.
- **FR-013**: Le système MUST restreindre les téléchargements à la liste d’hôtes GitHub du dépôt. Toute autre URL HTTPS, y compris après redirection, MUST être refusée. Le jeton MUST rester côté hôte et MUST NOT être exposé à l’agent.
- **FR-014**: Une pièce indisponible ou rejetée MUST rester non bloquante et MUST être signalée dans les pièces du ticket ou du commentaire de revue concerné.

### Key Entities

- **Pièce jointe**: Fichier issu du corps, d’un commentaire d’issue ou d’un retour de revue. Attributs visibles : chemin local, libellé, nom de fichier, type de contenu, disponibilité et motif d’indisponibilité.
- **Source**: Le couple corps d’issue + commentaires, ou l’ensemble d’un retour de revue. Chaque source a son propre plafond de téléchargements et d’entrées.
- **Référence**: URL citée hors bloc de code, classée soit comme source autorisée du dépôt, soit comme refus.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Pour un ticket qui cite jusqu’à 8 pièces acceptées parmi les sources autorisées, l’agent dispose des fichiers locaux avant son lancement, y compris pour un asset de release privé dont la redirection signée ne reçoit pas le jeton.
- **SC-002**: Après matérialisation, l’état Git du workspace ne liste aucune entrée du dossier de pièces, et un ajout global ne l’inclut pas.
- **SC-003**: Le prompt rendu nomme 100 % des pièces retenues du ticket, avec chemin, libellé, nom, type et disponibilité, pour chaque agent.
- **SC-004**: Le premier tour Codex reçoit chaque PNG, JPEG ou WebP disponible du ticket et aucune image locale pour un SVG, un PDF ou un texte.
- **SC-005**: Un commentaire d’issue qui contient une pièce acceptée est matérialisé avec le corps, dans le même plafond. Un échec de lecture des commentaires laisse la tentative se poursuivre.
- **SC-006**: Toute URL non autorisée, redirection non autorisée, fichier hors plafond ou format non conforme est rejetée, le jeton n’est pas envoyé à cet hôte, et la tentative ainsi que le retour de revue se terminent quand même.
- **SC-007**: Aucun téléchargement de pièce n’a lieu pendant le simple listage ou le rafraîchissement des tickets.

## Assumptions

- Les plafonds déjà en vigueur restent : 8 téléchargements et 16 entrées rapportées par source, 5 Mio par fichier, 10 secondes par échange, 3 redirections au plus.
- Le corps de l’issue et ses commentaires forment une seule source. Un retour de revue forme une autre source, avec son propre plafond.
- La lecture des commentaires s’arrête après trois pages de cent, ou plus tôt si le plafond de 16 entrées est atteint. Si le corps contient déjà 16 références, aucun commentaire n’est demandé.
- Les hôtes initiaux autorisés sont `github.com` pour `user-attachments/assets`, `user-attachments/files`, les releases `download` du même dépôt et les liens bruts du même dépôt ; `api.github.com` pour l’asset de release du même dépôt ; `user-images.githubusercontent.com` ; `private-user-images.githubusercontent.com` ; `raw.githubusercontent.com` pour ce seul dépôt. `objects.githubusercontent.com` et `release-assets.githubusercontent.com` ne sont autorisés qu’après redirection.
- Un lien `blob` n’est une pièce jointe que s’il porte `raw=true`. Il est alors ramené au contenu brut du même dépôt avant l’échange authentifié. Un chemin `/raw/` du même dépôt suit la même règle.
- Le jeton accompagne le premier échange vers le contenu brut du dépôt, vers l’URL de release du dépôt, vers l’URL d’asset d’API et vers `user-attachments/files`. Il n’accompagne ni `user-attachments/assets`, ni les domaines d’images, ni aucun saut après redirection.
- L’URL d’asset d’API est demandée comme fichier binaire, pas comme métadonnées JSON.
- Le type texte vient de l’extension du dernier segment de l’URL, sinon de celle du libellé du lien. La signature PDF et les signatures d’image priment sur l’extension.
- Un SVG reste accepté seulement s’il est un document bien formé de racine `svg`, sans déclaration de type ni entité externe.
- Il n’y a pas d’interrupteur de configuration. Les URL signées et le jeton restent sur l’hôte.
- Les pièces déjà présentes dans un bloc de code ou un commentaire HTML ne sont pas traitées.
