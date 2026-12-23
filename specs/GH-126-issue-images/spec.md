# Feature Specification: Images des tickets et des revues — GH-126

**Feature Branch**: `GH-126-issue-images`

**Created**: 2026-12-23

**Status**: Draft

**Input**: User description: "Télécharger et exposer les images des issues et des revues GitHub aux agents"

Symphony §§3.1, 4.1.1, 10.5 et 12. Les pièces jointes ne font pas partie du cœur textuel de l’issue (§4.1.1). Leur matérialisation côté hôte reste une extension d’adaptateur compatible avec l’architecture (§3.1) et les outils natifs (§10.5). Le prompt (§12) expose ensuite des fichiers locaux.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Consulter les images d’un ticket (Priority: P1)

Un agent prépare une tentative sur un ticket GitHub ou un élément de projet GitHub qui contient des maquettes ou des captures. Avant son premier tour, les images acceptées sont des fichiers locaux du workspace, y compris lorsque le dépôt est privé.

**Why this priority**: Sans ces fichiers, l’agent sandboxé ne peut pas voir l’interface ou le bug décrit par l’image.

**Independent Test**: Un ticket contenant des images raster et vectorielles, dont un lien d’asset privé, produit des fichiers locaux avant le lancement et un prompt qui les nomme.

**Acceptance Scenarios**:

1. **Given** un ticket `github` ou `github_project` avec des images PNG, JPEG, WebP ou SVG, **When** une tentative est préparée, **Then** chaque image acceptée est un fichier du dossier dédié du workspace avant le lancement de l’agent.
2. **Given** un dépôt privé dont les liens d’assets ne sont pas téléchargeables par un simple appel authentifié, **When** la tentative est préparée, **Then** les URLs signées temporaires sont résolues côté hôte et les images acceptées sont quand même locales.
3. **Given** la liste des tickets surveillés, **When** Meloetta interroge seulement les états, **Then** aucune image n’est téléchargée.

---

### User Story 2 - Montrer les images à tous les agents (Priority: P1)

Chaque agent lit les mêmes informations d’image dans le prompt rendu depuis le workflow. L’agent Codex reçoit en plus les images raster du ticket dès le premier tour. Les images vectorielles restent des fichiers à ouvrir.

**Why this priority**: Le besoin concerne Codex, Antigravity, Claude et Grok, pas un seul adaptateur.

**Independent Test**: Le rendu du workflow contient, pour chaque image, le chemin local, le texte alternatif, le nom de fichier et la disponibilité. Le premier tour Codex inclut les raster et pas les vectorielles.

**Acceptance Scenarios**:

1. **Given** des images acceptées et une image refusée, **When** le workflow est rendu, **Then** `issue.attachments` décrit chaque image et distingue les fichiers utilisables des images indisponibles.
2. **Given** une image PNG, JPEG ou WebP du ticket, **When** Codex démarre son premier tour, **Then** cette image lui est fournie comme image locale.
3. **Given** une image SVG du ticket, **When** Codex démarre son premier tour, **Then** elle n’est pas fournie comme image raster et reste un fichier local nommé dans le prompt.

---

### User Story 3 - Consulter les images d’une revue (Priority: P2)

Lorsqu’un agent lit les retours de revue d’une pull request, les images des commentaires et des fils non résolus sont aussi des fichiers locaux, cités dans le résultat de l’outil.

**Why this priority**: Les demandes de revue front-end s’appuient souvent sur une capture collée dans le commentaire, pas seulement dans le ticket.

**Independent Test**: Un retour de revue contenant des images dans un commentaire et dans un fil non résolu expose un chemin local pour chaque image acceptée.

**Acceptance Scenarios**:

1. **Given** une pull request avec des images dans les revues, les commentaires et les fils non résolus, **When** l’agent demande les retours, **Then** le résultat associe à ces textes les chemins locaux des images acceptées.
2. **Given** une image de revue refusée ou impossible à télécharger, **When** l’agent demande les retours, **Then** le résultat signale cette image comme indisponible et le reste du retour reste lisible.

---

### User Story 4 - Ignorer Git et les contenus dangereux (Priority: P1)

Les fichiers d’images ne doivent pas pouvoir être commités par erreur, et un lien ou un fichier hostile ne doit ni divulguer le jeton GitHub ni interrompre la tentative.

**Why this priority**: Les tickets viennent de tiers et les agents exécutent `git add` dans le workspace.

**Independent Test**: Après téléchargement, `git status` ne montre pas le dossier d’images. Une URL hors GitHub, une redirection vers un hôte inconnu, un fichier trop gros ou un SVG avec déclaration de type ou d’entité externe est ignoré, journalisé, et la tentative continue sans que le jeton ait été envoyé à cet hôte.

**Acceptance Scenarios**:

1. **Given** des images téléchargées dans le workspace, **When** on consulte l’état Git, **Then** le dossier dédié n’apparaît pas et un ajout global ne le prend pas.
2. **Given** une URL qui n’est pas un asset GitHub autorisé, ou une redirection vers un hôte non autorisé, **When** la tentative ou le retour de revue est préparé, **Then** l’image est indisponible, le jeton n’est pas transmis, et la tentative continue.
3. **Given** un fichier qui dépasse le plafond, un format autre que PNG, JPEG, WebP ou SVG, ou un SVG contenant une déclaration de type ou une entité externe, **When** il est rencontré, **Then** il est rejeté sans faire échouer la tentative.

### Edge Cases

- Un ticket sans image ne déclenche aucun téléchargement et ne change pas le prompt au-delà de la liste vide.
- Une partie des images échoue (quota, délai, URL expirée, format refusé) pendant que les autres sont enregistrées.
- Plus d’images que le plafond : les premières sont traitées, les suivantes sont signalées indisponibles sans téléchargement.
- Le même ticket est repris : les noms de fichiers restent déterministes et les fichiers précédents du dossier dédié ne laissent pas d’entrée Git.
- Un lien d’asset privé ne trouve pas d’URL signée : l’image est indisponible, les autres images continuent.
- Une revue sans pull request ne télécharge rien.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le système MUST télécharger les images du corps d’un ticket GitHub et d’un élément de projet GitHub uniquement pendant la préparation d’une tentative, jamais pendant le simple listage des tickets.
- **FR-002**: Le système MUST reconnaître les images citées en Markdown et en HTML dans le texte source.
- **FR-003**: Pour un asset privé non téléchargeable directement, le système MUST obtenir côté hôte le rendu HTML du ticket afin d’utiliser l’URL signée temporaire, sans exposer cette URL ni le jeton à l’agent.
- **FR-004**: Le système MUST accepter uniquement PNG, JPEG et WebP après inspection du contenu, et SVG seulement si le document est un SVG bien formé sans déclaration de type ni entité externe.
- **FR-005**: Le système MUST limiter les téléchargements aux hôtes d’assets GitHub prévus, y compris le contenu brut du même dépôt, et MUST refuser toute autre URL ainsi que toute redirection vers un hôte non autorisé.
- **FR-006**: Le système MUST NOT envoyer le jeton GitHub sur une redirection ni vers un domaine d’URL signée.
- **FR-007**: Le système MUST borner le nombre d’images par ticket et par retour de revue, la taille de chaque image et le délai de chaque téléchargement. Le comportement est actif sans réglage supplémentaire.
- **FR-008**: Le système MUST continuer la tentative lorsqu’une ou plusieurs images sont indisponibles et MUST le signaler explicitement.
- **FR-009**: Le système MUST déposer les fichiers dans un dossier dédié du workspace, sous des noms déterministes et assainis, et MUST faire ignorer ce dossier par Git pour `status` et un ajout global.
- **FR-010**: Le système MUST exposer chaque image du ticket dans le contexte de rendu du workflow (chemin local, texte alternatif, nom de fichier, disponibilité) pour tous les agents.
- **FR-011**: Le système MUST fournir à Codex, au premier tour seulement, les images raster disponibles du ticket comme images locales, et MUST laisser les SVG en fichiers locaux.
- **FR-012**: Le système MUST, lors de la lecture des retours de revue, télécharger les images des revues, commentaires et fils non résolus et MUST associer leurs chemins locaux au résultat, avec le même traitement d’échec que pour le ticket.

### Key Entities

- **Image de ticket**: Fichier issu du corps du ticket. Attributs visibles : chemin local, texte alternatif, nom de fichier, type d’image, disponibilité et motif d’indisponibilité.
- **Image de revue**: Même attributs, rattachée à un commentaire, une revue ou un message de fil, et stockée dans un sous-dossier distinct du même espace ignoré par Git.
- **Source**: Un corps de ticket, ou l’ensemble d’un retour de revue. Chaque source a son propre plafond d’images.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Pour un ticket qui contient jusqu’à 8 images acceptées, l’agent dispose des fichiers locaux avant son lancement, y compris pour un asset privé résolu par URL signée.
- **SC-002**: Après matérialisation, l’état Git du workspace ne liste aucune entrée du dossier d’images, et un ajout global ne l’inclut pas.
- **SC-003**: Le prompt rendu nomme 100 % des images retenues du ticket, avec chemin, texte alternatif, nom et disponibilité, pour chaque agent.
- **SC-004**: Le premier tour Codex reçoit chaque raster disponible du ticket et aucune image SVG en tant qu’image raster.
- **SC-005**: Un retour de revue qui contient des images acceptées dans les commentaires et les fils non résolus indique un chemin local pour chacune.
- **SC-006**: Toute URL non autorisée, redirection non autorisée, fichier hors plafond ou format non conforme est rejetée, le jeton n’est pas envoyé à cet hôte, et la tentative ainsi que le retour de revue se terminent quand même.
- **SC-007**: Aucun téléchargement d’image n’a lieu pendant le simple listage des tickets. La fonction est active par défaut.

## Assumptions

- Le plafond est de 8 images par ticket et de 8 images pour l’ensemble d’un retour de revue. Au-delà, les images supplémentaires sont indisponibles et ne sont pas téléchargées. Au plus 16 images sont décrites individuellement.
- Chaque image est limitée à 5 Mio et chaque échange réseau à 10 secondes. Au plus 3 redirections sont suivies, toutes vers un hôte autorisé, sans jeton.
- Les hôtes autorisés sont les assets `user-attachments` de GitHub, `user-images.githubusercontent.com`, `private-user-images.githubusercontent.com`, et `raw.githubusercontent.com` uniquement pour le dépôt du ticket ou de la pull request.
- Les formats raster sont reconnus par leur signature binaire. Le type annoncé par le serveur ou l’extension ne suffit pas.
- Le dossier ignoré par Git est `.meloetta/`. Les images de ticket vont dans `.meloetta/attachments/` et celles de revue dans `.meloetta/review-attachments/`.
- Il n’y a pas d’interrupteur de configuration : la fonction est toujours active avec ces plafonds.
- Les URL signées et le jeton restent sur l’hôte. L’agent ne reçoit que des chemins locaux et des statuts.
- Les images déjà présentes dans un bloc de code du ticket ne sont pas traitées comme des pièces jointes.
