# Spécification — Afficher la version de Meloetta (GH-96)

**Création** — 2026-12-13

**Statut** — Validée pour la planification

## Scénarios utilisateur et tests

### US1 — Identifier le binaire installé (P1)

Une personne qui exploite Meloetta ou un script de mise à jour peut identifier la version
installée directement depuis le binaire, dans un répertoire vide et sans identifiants.

**Test indépendant** — Exécuter `meloetta --version` et `meloetta -V` depuis un répertoire vide.

1. Chaque appel renvoie le code `0` et écrit une seule ligne `meloetta <version>` sur la sortie
   standard, sans demander de configuration ni valider de jeton.
2. L’aide présente les deux options. La vérification d’installation du README utilise
   `--version`.

### US2 — Vérifier la version d’une release (P2)

La personne qui publie une release peut associer le binaire distribué à son tag et détecter
un écart avant publication.

**Test indépendant** — Pour le tag `v0.4.0`, vérifier que le binaire extrait affiche
`meloetta 0.4.0` et qu’une sortie différente bloque la publication.

1. Pour un build de release, le binaire affiche la version du tag sans le préfixe `v`.
2. Pour un build sans version explicite, le binaire affiche la version du paquet.

### Cas limites

- Une version de build explicite vide utilise la version du paquet. Un préfixe `v` isolé
  suit la même règle, car il ne désigne aucune version.
- Les règles de lecture des arguments existants s’appliquent, y compris les valeurs de
  `--workflow` et `--port`, ainsi que les arguments de `agent-tool`.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Accepter `--version` et `-V`, écrire `meloetta <version>` sur la sortie standard
  et quitter avec le code `0` avant la lecture du workflow et la validation des jetons.
- **FR-002** — Embarquer la version explicite fournie pendant la compilation, après retrait
  d’un éventuel `v` initial. Utiliser la version du paquet en l’absence de valeur utilisable.
- **FR-003** — Compiler le binaire de release avec la version du tag `vX.Y.Z` et bloquer la
  publication si `--version` échoue ou affiche une version différente pour le binaire extrait.
- **FR-004** — Présenter `--version` et `-V` dans l’aide et utiliser `--version` dans la
  vérification d’installation du README.
- **FR-005** — Préserver le comportement de l’aide, du chemin du workflow explicite ou par
  défaut, de `--port`, de `agent-tool` et des codes de sortie existants.

### Exigences Symphony

- **§5.1 et §17.7** — Conserver la sélection et la validation du workflow au démarrage ainsi
  que les codes de sortie normaux et d’erreur. La consultation de version termine l’appel
  avant le démarrage du service.
- **§13.7 et §18.2** — Préserver la priorité de l’option `--port` sur le port configuré.
- **§2.2** — La version embarquée et son contrôle avant publication relèvent du déploiement.

## Critères de réussite

- **SC-001** — Les deux alias renvoient le code `0`, la même ligne de version et une sortie
  d’erreur vide dans un répertoire sans workflow, sans jeton.
- **SC-002** — Un build de release étiqueté `vX.Y.Z` affiche `meloetta X.Y.Z` et la vérification
  bloque un binaire qui ne rapporte pas cette version. Un build sans version explicite
  utilisable affiche la version de son paquet.
- **SC-003** — Les tests des formes de démarrage et de leurs erreurs continuent de réussir.
  L’aide affiche les deux alias et les instructions d’installation permettent de vérifier
  la version installée.
