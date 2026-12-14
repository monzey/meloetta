# Contrat — Publication GitHub

```yaml
tracker:
  kind: github
  provider:
    repository: monzey/arceus
    token: $MELOETTA_GITHUB_TOKEN
  required_labels: [meloetta, 'repo:rotom']
workspace:
  root: /srv/meloetta/rotom
  source: /srv/git/rotom
github_publish:
  repository: monzey/rotom
  base: main
  review:
    label: meloetta
    workflow: nix.yml
```

La branche de base et la PR résident dans `monzey/rotom`. La description de la PR contient `https://github.com/monzey/arceus/issues/<numéro>`. Les labels et commentaires de blocage portent sur cette issue. Les outils de publication et de revue gardent leurs arguments existants.

Le prompt peut utiliser `{{ publication_issue_prefix }}#<numéro>` dans une référence de fermeture. Le préfixe vaut `monzey/arceus` dans cet exemple et est vide lorsque la destination est le tracker.

Le champ `repository` peut être omis pour publier dans le tracker. Les branches historiques `meloetta/GH-<numéro>` continuent de fonctionner dans ce cas. Une publication interdépôts utilise une branche dans `meloetta/tracker/` qui inclut le dépôt d’origine.
