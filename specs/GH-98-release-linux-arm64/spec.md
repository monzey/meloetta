# Spécification — Distribution statique Linux ARM64

**Ticket** : GH-98
**Créée le** : 2026-12-13

## Scénarios et tests

### US1 — Publier une version Linux pour les deux architectures (P1)

Une personne qui maintient Meloetta publie le même tag pour les serveurs Linux x86_64 et aarch64. Chaque téléchargement est vérifié sur l’architecture qu’il cible.

**Test indépendant** : déclencher une publication pour un tag de test dans un dépôt de validation et vérifier les contrôles des deux compilations et les quatre fichiers joints au même tag.

1. Lorsqu’un tag `vX.Y.Z` est poussé, la publication joint les deux archives et leurs sommes à une seule release après validation des deux binaires.
2. Lorsqu’une publication est déclenchée manuellement pour un tag `vX.Y.Z` existant, elle utilise le code de ce tag et applique les mêmes contrôles.

### US2 — Installer Meloetta sur un serveur Linux (P2)

Une personne qui administre un serveur identifie son architecture, télécharge les fichiers correspondants et installe Meloetta avec les commandes du README.

**Test indépendant** : suivre le README sur chaque architecture avec les fichiers de la même version, vérifier la somme et afficher l’aide du binaire installé.

1. Sur un serveur `x86_64` ou `aarch64`, la documentation donne le nom de l’archive et explique comment la vérifier et l’installer.
2. Une archive dont la somme est incorrecte interrompt les commandes avant l’installation.

### Cas limites

- Un tag manuel invalide ou absent bloque la publication.
- Un échec de compilation ou de vérification sur l’une des architectures bloque la publication des fichiers de cette exécution.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Compiler le tableau de bord et produire, à partir des dépendances verrouillées du tag, un exécutable statique Linux musl pour `x86_64` et pour `aarch64`.
- **FR-002** — Vérifier pour chaque exécutable l’absence d’interpréteur ELF et de dépendances ELF partagées. Créer l’archive, vérifier sa somme SHA-256 et exécuter `--help` sur le binaire extrait sur l’architecture cible.
- **FR-003** — Joindre les deux archives `meloetta-<tag>-linux-<architecture>-musl.tar.gz` et leurs fichiers `.sha256` à une seule GitHub Release après réussite des deux compilations et de leurs vérifications.
- **FR-004** — Accepter le déclenchement par un push de tag `vX.Y.Z` et le déclenchement manuel pour un tag existant du même format. Utiliser le code du tag dans les deux cas.
- **FR-005** — Expliquer dans le README comment identifier l’architecture, choisir l’archive, vérifier sa somme et installer le binaire.

### Entités

- Une release est identifiée par un tag `vX.Y.Z` et contient une paire de fichiers par architecture.
- Une paire contient une archive avec l’exécutable `meloetta` et la somme SHA-256 de cette archive.

## Critères de réussite mesurables

- **SC-001** — Une publication réussie offre quatre fichiers vérifiés pour un seul tag, avec exactement une archive et une somme pour chacune des deux architectures.
- **SC-002** — Sur les deux architectures documentées, le binaire téléchargé et vérifié affiche son aide sans environnement de compilation.

## Hypothèses et conformité

- Meloetta conserve ses prérequis d’exécution documentés, dont Git, Bash et l’agent sélectionné.
- Le ticket porte sur la distribution. Les dépendances hôte et la découverte du workflow suivent les § 3.3 et § 5.1 de [SPEC.md](../../SPEC.md). Les contrôles automatisés couvrent le comportement de distribution selon le principe V de la constitution.
