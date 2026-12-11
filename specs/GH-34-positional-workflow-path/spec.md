# Spécification — Accepter un chemin de workflow positionnel (GH-34)

**Création** — 2026-12-11

**Statut** — Validée pour la planification

## Scénarios utilisateur et tests

### US1 — Sélectionner un workflow au lancement (P1)

Un opérateur peut utiliser une recette Symphony telle que `meloetta config/WORKFLOW.md`
avec le fichier de son choix. Les recettes Meloetta existantes continuent de fonctionner.

**Test indépendant** — Lancer le binaire depuis un dossier qui contient un workflow par défaut
et un autre workflow dans un sous-dossier. Identifier le fichier lu dans chaque cas.

1. Un chemin positionnel et `--workflow` sélectionnent chacun le fichier donné, absolu ou
   relatif au répertoire courant.
2. Sans chemin explicite, Meloetta charge `./WORKFLOW.md`.
3. Les deux formes explicites acceptent `--port` avant ou après le chemin et appliquent le
   port demandé. Sans chemin explicite, `--port` utilise le workflow par défaut.

### US2 — Corriger un lancement invalide (P2)

L’opérateur peut identifier la cause d’un refus et retrouver la syntaxe dans l’aide.

**Test indépendant** — Soumettre un choix de chemin ambigu, demander un fichier absent et
consulter `meloetta --help` depuis un dossier de test.

1. Plusieurs chemins positionnels ou plusieurs occurrences de `--workflow` produisent un
   diagnostic explicite. Combiner les deux formes produit un diagnostic de conflit dans les
   deux ordres.
2. Si le fichier est absent, le diagnostic indique le chemin demandé ou le chemin par défaut.
3. L’aide et la documentation de lancement présentent les deux formes, le choix par défaut
   et la combinaison avec `--port`.

### Cas limites

- Tout chemin du workflow est un seul argument. Un chemin qui contient des espaces se passe
  entre guillemets. Un nom commençant par `-` peut être passé sous la forme `./-nom`.
- Un conflit d’arguments ou l’impossibilité de lire le workflow interrompt le démarrage avant
  l’ouverture du tableau de bord.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Accepter un chemin de workflow positionnel et conserver la sélection avec
  `--workflow <chemin>`. **Symphony §5.1, §17.7.**
- **FR-002** — Utiliser `./WORKFLOW.md` sans choix explicite. **Symphony §5.1, §17.7.**
- **FR-003** — Accepter `--port` avant ou après chacune des deux formes explicites et
  conserver la priorité du port CLI sur `server.port`. **Symphony §13.7, §18.2.**
- **FR-004** — Renvoyer un code non nul et indiquer les chemins multiples ou le conflit
  entre syntaxe positionnelle et `--workflow`. **Symphony §17.7.**
- **FR-005** — Renvoyer un code non nul et indiquer le chemin sélectionné si son fichier
  est introuvable, y compris pour le choix par défaut. **Symphony §5.1, §17.7.**
- **FR-006** — Décrire les deux formes exclusives, le chemin par défaut et `--port` dans
  l’aide CLI et la documentation de lancement.

## Critères de réussite

- **SC-001** — Les deux formes seules, leurs quatre combinaisons avec `--port`, et les appels
  sans chemin explicite avec et sans `--port` sélectionnent le workflow attendu.
- **SC-002** — Les quatre configurations d’arguments conflictuelles et les trois modes de
  sélection d’un fichier absent échouent avec un diagnostic distinct selon la cause.
- **SC-003** — L’aide réussit sans fichier de workflow et l’aide comme la documentation
  permettent d’identifier la syntaxe, le chemin par défaut et l’usage avec `--port`.

## Hypothèses

La modification porte sur la sélection du fichier au démarrage. La résolution des chemins
internes du workflow et le cycle de vie du service suivent le comportement existant.
