# Meloetta

Meloetta orchestre des sessions Codex à partir de tickets GitHub Issues, avec une
copie de travail dédiée par ticket. Le MVP traite un ticket à la fois.

## Installer le binaire

Télécharge l’archive Linux x86_64 musl et son fichier `.sha256` depuis la même
[GitHub Release](https://github.com/monzey/meloetta/releases). Dans le dossier de
téléchargement, vérifie la somme, extrais le binaire et installe-le dans ton `PATH`.
Remplace `vX.Y.Z` par le tag téléchargé.

```sh
archive=meloetta-vX.Y.Z-linux-x86_64-musl.tar.gz
sha256sum -c "$archive.sha256" &&
  tar -xzf "$archive" meloetta &&
  install -Dm755 meloetta "$HOME/.local/bin/meloetta" &&
  "$HOME/.local/bin/meloetta" --help
```

Le binaire statique fonctionne sans toolchain Rust ni devenv. Installe `git`,
`bash` et `codex` sur la machine, laisse-les dans le `PATH` et authentifie Codex.

## Lancer le service

1. Prépare un clone local du dépôt à traiter et configure
   [WORKFLOW.md](WORKFLOW.md). Renseigne le dépôt GitHub, l’étiquette de routage
   et une racine d’espaces de travail située hors du dépôt source.
2. Charge un jeton GitHub limité à la lecture des Issues du dépôt dans
   `MELOETTA_GITHUB_TOKEN`. Applique l’étiquette de routage aux tickets voulus.
3. Depuis la racine du clone, lance `meloetta`. Pour utiliser un autre fichier,
   lance `meloetta --workflow /chemin/vers/WORKFLOW.md`. Une source relative
   dans le workflow est résolue depuis le répertoire courant.

## Publier une version

Le [workflow de release](.github/workflows/release.yml) se déclenche lorsqu’un
tag stable `vX.Y.Z` est poussé. Il teste le code du tag, compile le binaire
statique, valide l’archive et attache l’archive et sa somme à la release.
Le même workflow peut être lancé manuellement depuis l’onglet Actions avec un
tag existant si le déclenchement automatique n’a pas eu lieu.
