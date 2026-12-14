# Valeurs de version

| Valeur | Origine et règle |
|--------|-----------------|
| Version explicite | `MELOETTA_VERSION` au moment de la compilation. Retirer un seul `v` initial. |
| Version du paquet | `CARGO_PKG_VERSION`. S’applique si la valeur explicite est absente ou vide après retrait du préfixe. |
| Version embarquée | Valeur résolue à la compilation utilisée par les deux alias CLI. |

Le tag de release validé suit le format `vX.Y.Z` et fournit la version explicite.
