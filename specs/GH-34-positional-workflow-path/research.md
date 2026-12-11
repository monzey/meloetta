# Décisions techniques — GH-34

## Sélection du chemin

Étendre l’analyseur existant et conserver les chemins natifs. Les formes
positionnelle et nommée jouent le même rôle au démarrage. Refuser leurs
combinaisons évite de choisir une priorité implicite. Une bibliothèque
supplémentaire apporterait peu à cette grammaire.

## Diagnostic de lecture

Inclure le chemin et l’erreur système lors de la lecture effective du fichier.
Cette lecture permet aussi de détecter les échecs de permission ou de format
de fichier. Un contrôle d’existence préalable offrirait une information moins
complète et créerait un intervalle entre vérification et lecture.

## Validation

Combiner des tests de l’analyseur et du binaire. Les premiers constatent le port
retenu. Les seconds distinguent les workflows grâce aux diagnostics de
prévalidation, avant l’ouverture d’un port ou le contact avec GitHub.
