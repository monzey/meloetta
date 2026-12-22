# Données
Le tag commence par v et doit pouvoir figurer dans la référence Nix.
L'entrée racine `meloetta` désigne un nœud dont `original.ref` devient
`refs/tags/<tag>` et dont `locked.rev` est résolu.
La fermeture de ce nœud peut changer, y compris ses dépendances non
partagées. Les autres entrées racine et les nœuds qu'elles atteignent,
notamment `bonsly-private`, restent identiques.
Une différence validée crée ou actualise la PR du tag. Une absence de
différence termine le traitement.
