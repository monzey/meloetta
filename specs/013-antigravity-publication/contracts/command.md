# Contrat — Commande de publication Antigravity

Quand `agent.kind: antigravity` et `github_publish` sont actifs, le prompt donne la commande locale et l’adresse du canal de la tentative. À l’activation de `github_publish.review`, elle expose aussi les deux outils de revue. L’opérateur doit autoriser la commande locale selon la politique headless du CLI.

```text
meloetta agent-tool <socket> <outil> '<objet JSON>'
```

Les arguments respectent les [contrats de publication](../../004-publish-pull-request/contracts/github-publish.md) et [de revue](../../007-resume-pull-review/contracts/github-review.md). La sortie est un objet JSON avec `success` et `text`. Le code zéro indique que l’outil a répondu, y compris si `success` vaut `false`. Un problème de transport ou de syntaxe de la commande utilise un code non nul. Aucun appel n’est possible via ce canal après la tentative.

Chaque appel est sérialisé par Meloetta et rattaché au ticket et à la copie actifs. Seul `github_publish` pousse. `github_review_feedback` lit les retours et `github_handoff` applique les conditions de CI puis de routage. Le binaire appelé par Antigravity transmet la requête sur le canal local avec son environnement filtré. Les accès GitHub restent dans le service.
