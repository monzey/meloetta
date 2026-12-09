# Validation — GH-15

Depuis la racine du dépôt, avec Git, Bash et la chaîne Rust fournie par devenv

```sh
devenv shell cargo test --locked
```

Les doubles couvrent la publication et la remise après succès de la CI, la réconciliation pendant le retrait et la conservation de la copie. Un redémarrage avant relabel garde le ticket en attente. Après relabel, la lecture retourne les retours de la même PR et le push y publie le second SHA.

Les cas d’échec couvrent le retrait rejouable sans nouveau push, une CI en attente ou d’un autre SHA, et une PR fermée, fusionnée ou hors périmètre.
