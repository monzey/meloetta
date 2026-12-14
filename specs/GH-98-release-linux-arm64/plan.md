# Plan — Distribution statique Linux ARM64

**Ticket** : GH-98 · **Spécification** : [spec.md](spec.md)

## Résumé

Faire produire et vérifier les archives par une matrice native de deux jobs. Un job dépendant télécharge les deux paires et crée la release du tag avec les quatre fichiers.

## Contexte technique

- GitHub Actions sur Ubuntu 24.04 x86_64 et ARM64, Rust stable avec les cibles musl, Node 22 et Vite.
- Cargo utilise le verrou en mode `--locked`. Le compilateur C et l’éditeur de liens musl proviennent de `musl-tools` sur chaque runner natif.
- Les jobs utilisent les actions officielles d’artefacts épinglées à des commits. Cette dépendance de CI rassemble les résultats avant l’appel à GitHub CLI.
- Les tests locaux comprennent `actionlint`, la suite Cargo ciblée du ticket et un test de contrat de publication sans réseau. Les contrôles natifs de chaque binaire s’exécutent dans le workflow de release.

## Contrôle de la constitution

Les § 3.3 et § 5.1 de Symphony restent applicables aux prérequis et à la configuration du service. Cargo compile et teste Meloetta. Devenv reste l’environnement de validation lorsqu’il est utilisable. Les adaptateurs et leurs autorisations sont hors périmètre. Les tests de contrat, les contrôles ELF et l’exécution après extraction couvrent les comportements observables de la distribution. Les outils ajoutés sont limités à la CI.

## Conception

- [Recherche](research.md) — runners et passage des artefacts.
- [Modèle](data-model.md) et [contrat des fichiers](contracts/release-assets.md).
- [Validation](quickstart.md) — contrôles locaux et scénario GitHub.
- Le workflow et le README portent la fonctionnalité. `tests/release_contract.rs` charge le workflow réel. `package.nix` inclut ce fichier YAML dans les sources de la construction Nix pour que le même test puisse s’y exécuter.

Le contrôle après conception confirme que les deux runners partagent la recette du binaire et que le seul job avec autorisation d’écriture attend leur réussite.
