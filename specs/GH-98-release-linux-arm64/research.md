# Recherche — Distribution statique Linux ARM64

## Compilation native

La matrice associe `ubuntu-24.04` à `x86_64-unknown-linux-musl` et `ubuntu-24.04-arm` à `aarch64-unknown-linux-musl`. Le workflow Nix du dépôt utilise déjà ces deux runners. La compilation croisée exigerait un compilateur supplémentaire et laisserait l’exécution du binaire ARM à un autre environnement. [Runners GitHub](https://docs.github.com/en/actions/how-tos/write-workflows/choose-where-workflows-run/choose-the-runner-for-a-job) · [Cibles Rust](https://doc.rust-lang.org/stable/rustc/platform-support.html) · [Paquet Ubuntu musl-tools](https://packages.ubuntu.com/fr/noble/musl-tools).

## Publication après vérification

Utiliser un artefact Actions par architecture et un job qui dépend de la matrice. Chaque nom d’artefact identifie son architecture, ce qui permet aussi de remplacer l’artefact d’un job rejoué. Un seul appel à `gh release create --verify-tag` reçoit les quatre chemins attendus et conserve la génération des notes. Publier depuis les jobs de compilation exposerait une release partielle si l’autre architecture échouait. [Upload v7.0.2](https://github.com/actions/upload-artifact/releases/tag/v7.0.2) · [Download v8.0.2](https://github.com/actions/download-artifact/releases/tag/v8.0.2) · [GitHub CLI](https://cli.github.com/manual/gh_release_create).
