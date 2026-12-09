# Décisions pour GH-10

## Ancrage au chargement du fichier

`Workflow::load` dispose du chemin sélectionné par le CLI. La résolution ici couvre
les appels directs comme `--workflow`, tandis que `Workflow::parse` accepte toujours un texte
sans chemin d’origine. Un calcul dans `main` manquerait les autres lecteurs de fichiers.

Résoudre le dossier contenant l’entrée sélectionnée, y compris si le chemin donné au CLI
commence par `../`. Le répertoire est canonisé seul. La racine configurée est ensuite jointe
sans canonisation afin que `Workspaces::new` puisse encore rejeter ses propres composants
interdits et liens symboliques. Le contrôle de chevauchement avec la source s’applique au
chemin obtenu.

## Expansions des chemins locaux

Appliquer les références `$VAR` puis le composant initial `~` aux deux champs locaux
`workspace.root` et `workspace.source`. Les valeurs d’environnement sont lues une seule fois
par référence, sans développer de nouvelles références `$VAR` dans leur contenu. Si le résultat
commence par le composant `~`, appliquer ensuite l’expansion du dossier personnel. Une variable
absente ou vide donne une erreur liée au champ. Un résultat relatif déclenche ensuite l’ancrage
propre au champ.
La source relative conserve sa base historique, le répertoire courant. Le texte d’une
commande ou du prompt garde sa syntaxe et son traitement actuels.

Le profil MVP exige actuellement une racine explicite et un dépôt source local. Ce ticket
porte sur l’interprétation des valeurs configurées.
