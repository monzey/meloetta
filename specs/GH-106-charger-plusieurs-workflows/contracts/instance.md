# Contrat de lancement et de supervision

```sh
meloetta --workflow rotom/WORKFLOW.md --workflow bonsly/WORKFLOW.md \
  --max-concurrent-agents 2 --port 8080
```

`--workflow` se répète. Un chemin positionnel reste utilisable seul. Sans chemin,
`./WORKFLOW.md` est chargé. La limite globale explicite est un entier positif.
Sans limite explicite, un workflow seul garde sa limite dynamique et plusieurs
workflows partagent le minimum de leurs limites de démarrage.

Le port CLI a priorité. En son absence, les ports YAML déclarés doivent
coïncider si plusieurs workflows sont chargés. Un seul workflow conserve ses
URL existantes. En mode multi-workflows, la racine HTTP référence les vues
`/workflows/<rang>/` et leurs API `/workflows/<rang>/api/v1/…`. Le rang commence
à 1 et suit l’ordre du lancement. Un drainage demandé à l’instance s’applique
à tous les workflows.
