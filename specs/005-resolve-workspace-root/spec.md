# Spécification de la résolution de `workspace.root` depuis le workflow

- **Branche de travail** — `main`
- **Création** — 2026-12-08
- **Statut** — Validée pour la planification
- **Demande** — GH-10. Ancrer la racine des copies dans le dossier du workflow sélectionné.

## Scénarios utilisateur et tests

### Scénario 1 — Lancer un workflow depuis un autre dossier (P1)

L’opérateur sélectionne un fichier avec `--workflow` et retrouve les copies au même emplacement
quel que soit son répertoire de lancement.

**Test indépendant** — Lancer Meloetta depuis un dossier voisin du workflow, avec `workspace.root`
égal à `copies`, puis observer où la racine est créée.

1. Avec `--workflow ../config/WORKFLOW.md`, la racine est `config/copies`.
2. Avec un chemin absolu vers le même fichier, la racine est également `config/copies`.
3. Avec le workflow par défaut, `copies` est créée dans le dossier de lancement.
4. Une racine configurée avec un chemin absolu désigne toujours le même dossier.

### Scénario 2 — Configurer des chemins locaux portables (P1)

L’opérateur utilise son dossier personnel ou une variable d’environnement pour partager une
configuration entre plusieurs installations.

**Test indépendant** — Fournir un dossier personnel et des variables de test lors du lancement,
puis vérifier la racine créée et que le dépôt source choisi est accepté.

1. `~/copies` désigne `copies` dans le dossier personnel. `$BASE/copies` suit la valeur de `BASE`.
2. Si `BASE` contient un chemin relatif, la racine obtenue reste relative au dossier du workflow.
   Si `BASE` vaut `~`, `$BASE/copies` désigne `copies` dans le dossier personnel.
3. `workspace.source` accepte les mêmes expansions. Un chemin source relatif continue à être
   interprété depuis le répertoire courant.
4. Une référence absente ou vide bloque le démarrage avec un diagnostic qui identifie le champ.

### Cas limites

- Une racine contenant `..`, un lien symbolique dans le chemin de la racine, un chevauchement
  avec le dépôt source ou une racine accessible en écriture à d’autres utilisateurs est refusé
  après expansion, selon les contrôles applicables à la création des espaces.
- Un chemin local vide dans la configuration provoque une erreur de démarrage.
- Le dossier contenant l’entrée du fichier sélectionné est résolu sur le système de fichiers.
  Si le fichier lui-même est un lien, son dossier de sélection sert de base.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le service DOIT résoudre la racine relative depuis le dossier du workflow
  sélectionné, pour le fichier par défaut comme pour `--workflow`. Une racine absolue conserve
  sa destination. **Symphony §5.1, §5.3.3, §6.1, §9.1, §17.1.**
- **FR-002** — Le service DOIT développer `~` en tête de chemin et les références `$VAR` dans
  `workspace.root` et `workspace.source`. Les références sont développées avant le composant
  initial `~`. Un chemin vide ou une variable absente ou vide DOIT produire une erreur de
  configuration sans afficher sa valeur. L’ancrage des chemins relatifs intervient après
  expansion. Les autres champs restent sous leurs propres règles. **Symphony §6.1, §17.1.**
- **FR-003** — Toute racine calculée DOIT passer par les contrôles existants de sécurité des
  espaces, y compris les refus liés aux liens, à `..`, au chevauchement et aux permissions.
  **Symphony §9.5, §17.2.**

### Entités principales

- **Workflow sélectionné** — Fichier de configuration et dossier de référence de la racine.
- **Racine des espaces de travail** — Dossier absolu validé où sont créées les copies des tickets.

## Critères de réussite

### Résultats mesurables

- **SC-001** — Les trois modes de sélection du scénario 1 créent leur racine attendue. Pour
  les deux sélections explicites, la racine relative n’est pas créée dans le dossier de lancement.
  Une racine absolue est créée à la destination configurée.
- **SC-002** — Les cas `~`, `$VAR` absolu, `$VAR` relatif, `$VAR` valant `~` et source locale du
  scénario 2 se résolvent aux emplacements attendus. Les références absentes et vides ainsi que
  les valeurs vides de `workspace.root` et `workspace.source` provoquent chacune un échec.
- **SC-003** — Aucun des chemins de racine interdits des cas limites ne permet de démarrer le service.

## Hypothèses

- Le profil MVP continue d’exiger `workspace.root` et `workspace.source` dans sa configuration.
- `~` désigne le dossier personnel lorsque le premier composant est `~`. Les références
  `$VAR` suivent la forme documentée par Symphony, sans évaluation de commande.
