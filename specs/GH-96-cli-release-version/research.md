# Décisions — Version de Meloetta

## Embarquer la valeur à la compilation

`build.rs` enregistre la version résolue auprès de Cargo et déclare explicitement la variable
surveillée. Le binaire garde donc la version de son propre build lorsque son environnement
d’exécution change. La modification du manifeste pendant une release obligerait aussi à gérer
le verrou Cargo. La lecture de Git serait inadaptée aux sources du paquet Nix et aux archives.
La résolution est isolée dans une fonction Rust testable sans lancer Cargo depuis un test.

## Suivre la lecture existante des arguments

Les deux options de version sont reconnues comme une action du parseur, au même niveau que
l’aide. La consommation des valeurs de `--workflow` et `--port` suit les règles existantes.
La détection de `agent-tool` en tête reste prioritaire. Une recherche brute d’un alias dans
tous les arguments confondrait une valeur de paramètre avec une option.

## Vérifier l’archive réellement distribuée

Le contrôle de version suit l’extraction déjà effectuée dans `Verify and package`.
Il couvre ainsi le fichier publié et conserve les contrôles d’aide, d’intégrité et d’ELF.
