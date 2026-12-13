# Fichiers d’une GitHub Release Linux

| Architecture (`uname -m`) | Archive | Somme |
| --- | --- | --- |
| `x86_64` | `meloetta-<tag>-linux-x86_64-musl.tar.gz` | `meloetta-<tag>-linux-x86_64-musl.tar.gz.sha256` |
| `aarch64` | `meloetta-<tag>-linux-aarch64-musl.tar.gz` | `meloetta-<tag>-linux-aarch64-musl.tar.gz.sha256` |

La somme contient le nom de base de l’archive et passe `sha256sum -c` lorsque les fichiers sont dans le même dossier. L’exécutable `meloetta` est à la racine de l’archive et accepte `--help` après extraction.
