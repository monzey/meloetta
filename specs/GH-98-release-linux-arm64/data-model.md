# Modèle de distribution

- **Tag** — Référence existante de forme `vX.Y.Z`, associée à une GitHub Release.
- **Paire de fichiers** — Une archive `meloetta-<tag>-linux-<architecture>-musl.tar.gz` contenant un seul exécutable `meloetta` à sa racine et un fichier de somme `<archive>.sha256`. L’architecture vaut `x86_64` ou `aarch64`.
- **Paire vérifiée** — L’ELF est statique, la somme SHA-256 est valide et le binaire extrait affiche son aide sur le runner natif. La release nécessite une paire vérifiée par architecture.
