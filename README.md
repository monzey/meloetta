# Meloetta

Meloetta orchestre des sessions Codex à partir de tickets GitHub Issues, avec une
copie de travail dédiée par ticket. Le MVP traite un ticket à la fois.

## Installer avec NixOS ou Home Manager

Le flake fournit un paquet pour `x86_64-linux` et `aarch64-linux`.
Ajoute Meloetta aux entrées de ton flake.

```nix
inputs.meloetta.url = "github:monzey/meloetta";
```

Dans un module qui reçoit `pkgs` et a accès à `inputs`, ajoute le paquet à
`environment.systemPackages` pour NixOS.

```nix
environment.systemPackages = [
  inputs.meloetta.packages.${pkgs.stdenv.hostPlatform.system}.default
];
```

Pour Home Manager, utilise la même liste dans `home.packages`. Sans flakes,
utilise `pkgs.callPackage /chemin/vers/meloetta/package.nix { }` dans ta liste
de paquets, avec une version de Nixpkgs capable de compiler les dépendances
Rust du projet.

Si ton module attend `inputs` en argument, transmets-le via
`specialArgs` pour NixOS ou `extraSpecialArgs` pour Home Manager
(`home-manager.extraSpecialArgs` si Home Manager est intégré à NixOS).

Après avoir appliqué ta configuration, vérifie l’installation avec
`meloetta --help`. Le paquet fournit Git et Bash à Meloetta. Installe Codex
séparément, rends-le accessible dans le `PATH`, puis authentifie-le avec
`codex login`. Meloetta utilise `codex app-server`.

Depuis un clone de Meloetta, `nix build` permet aussi de vérifier le
paquet localement avec `./result/bin/meloetta --help`.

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

`agent.max_turns` fixe le nombre maximal de tours Codex par tentative. Il accepte
un entier strictement positif et vaut 20 par défaut. Le workflow du dépôt fixe
explicitement cette limite à 1. Après chaque tour réussi, Meloetta relit le ticket.
Tant que le ticket reste actif et routable et que le plafond le permet, le tour
suivant se déroule dans le même processus et le même thread Codex.

## Publier une version

Le [workflow de release](.github/workflows/release.yml) se déclenche lorsqu’un
tag stable `vX.Y.Z` est poussé. Il teste le code du tag, compile le binaire
statique, valide l’archive et attache l’archive et sa somme à la release.
Le même workflow peut être lancé manuellement depuis l’onglet Actions avec un
tag existant si le déclenchement automatique n’a pas eu lieu.
