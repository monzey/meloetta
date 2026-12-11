# Contrat — Sélection d’un dossier de ticket

- `create-new-feature.sh --json --issue GH-N --short-name <slug> <titre>` sélectionne
  ou crée le dossier et retourne son fichier `SPEC_FILE`. Si la branche courante est
  `meloetta/GH-N`, elle fournit l’identifiant par défaut et doit correspondre à un
  identifiant explicite. Le mode ticket refuse `--number` et `--timestamp`.
- Une seule correspondance `specs/GH-N-*/` est réutilisée automatiquement. Plusieurs
  correspondances provoquent un échec avant toute modification. `--dry-run` donne
  le chemin prévu sans rien écrire.
- La création utilise le template composé et persiste le chemin avec le mécanisme
  habituel de Spec Kit. Si le template de départ manque, la création échoue avant
  d’écrire. Une spécification existante est conservée.
- Les commandes en aval résolvent d’abord `SPECIFY_FEATURE_DIRECTORY`, puis le
  dossier de l’identifiant de la branche Meloetta, puis `.specify/feature.json`
  hors branche de ticket. Sur une branche de ticket sans correspondance, préparer
  le dossier du ticket ou sélectionner explicitement le dossier historique identifié.
- Les numérotations historiques et les templates gardent leurs points d’entrée.
