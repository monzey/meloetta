# Distribution du binaire Meloetta

## Scénario

Une personne qui maintient Meloetta pousse un tag de version stable `vX.Y.Z`.
GitHub Actions teste le code et publie dans la release de ce tag une archive
contenant le binaire Linux x86_64 musl statique et un fichier SHA-256 associé.
En cas d’échec des tests, de la compilation ou de la vérification du binaire,
la publication est bloquée.

## Critères d’acceptation

- Le binaire n’a ni interpréteur ELF ni dépendance ELF dynamique. Il affiche
  son aide sur Linux x86_64 sans configuration.
- La somme SHA-256 est utilisable avec `sha256sum -c` et l’archive contient
  un exécutable `meloetta`.
- La documentation indique les prérequis, la configuration et le lancement.

Le format de distribution relève du déploiement (§ 2.2 de [Symphony](../../SPEC.md)).
Les prérequis documentés reprennent les dépendances externes (§ 3.3) et la
découverte de la configuration (§ 5.1).
