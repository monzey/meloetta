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

## Passer un ticket en revue

Décommente `github_publish` dans le workflow et renseigne `base` avec la branche
de destination, par exemple `main`. Les noms `meloetta` et `meloetta/*` sont
réservés aux branches des tickets, quelle que soit la casse. Le dépôt de
publication est `tracker.provider.repository`. Le service utilise un jeton GitHub dédié dans
`MELOETTA_GITHUB_PUBLISH_TOKEN`, limité à ce dépôt, avec les permissions
`Contents: Read and write` et `Pull requests: Read and write`. Garde le jeton
de lecture des issues dans `MELOETTA_GITHUB_TOKEN`.

La publication nécessite un Codex app-server qui prend en charge les outils
dynamiques expérimentaux et une identité Git locale pour créer les commits.
Le bac à sable autorise l'écriture Git dans la copie du ticket. Le processus Codex
garde son environnement filtré et Meloetta réalise l'accès GitHub côté hôte.

Après les contrôles prescrits par le workflow, Codex appelle `github_publish`
avec `commit` (le SHA complet de HEAD), `summary` et `checks`. Une demande
explicite déclenche le push sur `meloetta/GH-<numéro>` et l'ouverture ou la
réutilisation de la PR. Meloetta actualise au besoin la section de description
qui contient le SHA et les vérifications, en conservant les notes de revue
ajoutées autour. Le résultat donne le lien de la PR ou l'étape en échec.
La même demande peut être rejouée avec le commit conservé dans la copie.
L'issue reste ouverte pour la revue. Une remise réussie suspend le routage
de ce ticket pendant la vie du processus Meloetta. Au redémarrage, l'étiquette
de routage décide de l'éligibilité comme pour les autres tickets.

[Contrat de publication](specs/004-publish-pull-request/contracts/github-publish.md)

## Valider un commit sur l’hôte

Active `validation` dans le workflow chargé par le service. Place le lanceur,
son workflow et ses dépendances dans des emplacements administrés en dehors de
`workspace.root`. Meloetta lance la commande avec un environnement vide et
ajoute deux arguments, le chemin de la copie et le SHA courant. Codex garde
sa politique réseau et reçoit le résultat via `validate_ticket`. Une publication
exige alors une validation réussie pour le même SHA dans la tentative.

Sur un hôte Linux avec Nix et les espaces de noms nécessaires à Bubblewrap,
récupère les dépendances avant de lancer Meloetta. Depuis le dépôt source
approuvé, utilise `devenv shell` puis exécute ces commandes dans ce shell.
Choisis un dossier opérateur extérieur aux copies.

```sh
validation_dir="$HOME/.local/share/meloetta-validation"
mkdir -p "$validation_dir"
install -m 0644 scripts/validate-meloetta.sh "$validation_dir/validate-meloetta.sh"
cargo vendor --locked "$validation_dir/vendor"
printf 'bash=%s\nbwrap=%s\ntools=%s\n' "$(command -v bash)" "$(command -v bwrap)" "$PATH"
```

Reporte les chemins absolus affichés dans cette configuration. Le chemin des
outils doit inclure, sous `/nix/store`, Bash, Git, Python, Cargo, Rustc, Rustfmt et
le compilateur C. Le répertoire fourni à la validation contient les
dépendances préparées par `cargo vendor`.

```yaml
validation:
  command:
    - /nix/store/…/bin/bash
    - /home/…/meloetta-validation/validate-meloetta.sh
    - /nix/store/…/bin/bwrap
    - "/nix/store/…/bin:/nix/store/…/bin"
    - /home/…/meloetta-validation/vendor
  timeout_ms: 900000
```

Le lanceur extrait le commit dans un espace jetable. Bubblewrap fournit une
boucle TCP locale, un espace réseau isolé et un accès en lecture aux sources
ainsi qu’aux dépendances. La suite exécute le contrôle de formatage et tous
les tests Cargo, dont `tests/github_contract.rs`.

Un empêchement du lanceur ou de la boucle locale apparaît dans le journal
`validation_blocked` avec le ticket, la commande et la cause. Les arguments de
lancement et le premier diagnostic d’erreur du lanceur doivent être dépourvus
de secrets puisqu’ils figurent dans les journaux. Le blocage libère le
créneau et suspend les relances, y compris après redémarrage. Après correction
de la cause, exécute la commande suivante avec la même configuration et depuis
le même répertoire de lancement si la configuration contient des chemins relatifs.

```sh
meloetta --workflow /chemin/vers/WORKFLOW.md --resume GH-16
```

Pour le parcours réel jusqu’à la PR et son compte rendu, suis la
[recette GH-16](specs/005-validate-ticket/quickstart.md).

## Publier une version

Le [workflow de release](.github/workflows/release.yml) se déclenche lorsqu’un
tag stable `vX.Y.Z` est poussé. Il teste le code du tag, compile le binaire
statique, valide l’archive et attache l’archive et sa somme à la release.
Le même workflow peut être lancé manuellement depuis l’onglet Actions avec un
tag existant si le déclenchement automatique n’a pas eu lieu.
