# Publier une version

Le [workflow de release](../.github/workflows/release.yml) se déclenche lorsqu’un
tag stable `vX.Y.Z` est poussé. Il teste le code du tag, compile le binaire
statique, valide l’archive et attache l’archive et sa somme à la release.
Le même workflow peut être lancé manuellement depuis l’onglet Actions avec un
tag existant si le déclenchement automatique n’a pas eu lieu.

## Proposer la mise à jour dans Bonsly

À chaque push de tag `v*`, [Bump Bonsly](../.github/workflows/bump-bonsly.yml)
propose une PR vers `monzey/bonsly:master` pour `flake.nix` et
`flake.lock` à la racine du dépôt. Il épingle `meloetta` sur `refs/tags/<tag>`, y compris
lorsque l'entrée est écrite `github:monzey/meloetta/<tag>`. Les autres
entrées racine, dont `bonsly-private`, restent inchangées. La fermeture de
dépendances propre à Meloetta peut suivre cette révision. La fusion reste
manuelle après validation par la CI de Bonsly.

Dans les secrets Actions de Meloetta, configurer `BONSLY_BUMP_TOKEN` avec
un jeton dédié ayant les droits suivants.

| Dépôt | Droits requis |
|---|---|
| `monzey/bonsly` | Contents et Pull requests en lecture et écriture |
| `monzey/meloetta` | Contents en lecture pour la résolution Nix |

Pour reprendre une publication, lancer **Actions → Bump Bonsly → Run workflow**
avec le tag existant dans `tag`, ou sélectionner ce tag comme référence
et laisser le champ vide. Utiliser un nom de version Git commençant par
`v` composé de lettres ASCII, chiffres, points, tirets, `_` ou `+`.
Chaque tag réutilise sa branche `automation/meloetta-<tag>` et sa PR ouverte.
