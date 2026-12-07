# Tâches de distribution

- [X] T001 Créer le workflow de test, compilation, vérification et publication dans `.github/workflows/release.yml`.
- [X] T002 Documenter l’installation et les dépendances d’exécution dans `README.md`.
- [X] T003 Valider localement le workflow, le binaire et l’archive de `.github/workflows/release.yml`, sans publier.

## Résultats de validation

- `actionlint` accepte le workflow et les 17 tests Cargo passent sous devenv.
- Le binaire musl a été compilé sur NixOS avec la révision nixpkgs de `devenv.lock`.
  Il passe le contrôle ELF du workflow. L’exécutable extrait affiche son aide sur NixOS.
- L’archive contient `meloetta` et le fichier de somme passe `sha256sum -c`.
  Le même contrôle refuse le binaire dynamique de développement.
- L’exécution sur le runner GitHub et la publication restent à vérifier au premier tag.
