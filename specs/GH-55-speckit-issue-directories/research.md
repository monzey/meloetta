# Recherche — Dossiers Spec Kit par ticket

## Convention de nommage

**Décision** Employer `GH-N` comme préfixe de dossier, avec un slug descriptif.
**Motif** L’identifiant reste stable entre copies et se distingue des anciens préfixes.
**Alternative étudiée** `--number N` considère le nombre comme une préférence et prend
le prochain numéro libre en cas de collision. Un préfixe dédié préserve ce comportement
historique et évite ce repli dans Meloetta.

## Reprise

**Décision** Chercher le préfixe exact avant de générer le slug, réutiliser l’unique
correspondance et signaler les doublons.
**Motif** Un titre modifié ou une sélection locale absente ne change pas l’identité.
**Alternative étudiée** Une recherche par slug dépend du titre. Le seul pointeur local
dépend de l’historique de la copie.

## Résolution du contexte

**Décision** Garder la sélection explicite, puis déduire le ticket d’une branche
`meloetta/GH-N`. En HEAD détaché, réutiliser le pointeur local remis à jour à
partir de l’identifiant fourni au démarrage ou à la reprise.
**Motif** La branche donne un contexte sans état local. En HEAD détaché, le workflow
connaît le ticket et peut rétablir cet état.
**Alternative étudiée** Déduire l’identité du chemin de la copie échouerait après
son déplacement.
