# Contrat — Dépendances GitHub et prompt Liquid

## Lecture

`GET /repos/{owner}/{repo}/issues/{number}/dependencies/blocked_by?per_page=100` s’applique aux issues actives qui possèdent tous les labels requis. La liste de sélection renvoie également les issues bloquées avec `dispatchable=false` pour que l’orchestrateur applique ses règles. L’actualisation d’une issue utilise les mêmes conditions d’enrichissement, notamment lors d’une relance. Les pull requests et les issues terminales ne déclenchent pas cette lecture.

- `200` retourne une liste paginée d’issues. Chaque entrée contient les champs `id`, `number`, `state` et peut fournir `repository_url` pour qualifier le dépôt. La normalisation suit le [modèle](../data-model.md).
- `501` à la première page, sans signal de quota, signifie que l’instance ne fournit pas la fonctionnalité. Considérer la liste vide pour cette lecture uniquement.
- `404`, `501` sur une page suivante et les autres erreurs HTTP invalident la lecture. Il en va de même en cas d’erreur réseau, de quota, de corps invalide ou de pagination non sûre. Le résultat est atomique. Le poll de sélection est ignoré sur erreur et réessaie au cycle suivant. Le poll de réconciliation conserve la tentative en cours en cas d’erreur d’actualisation. Une erreur lors du contrôle entre deux tours suit la politique habituelle de relance.
- Les liens `next` respectent l’origine du client, les boucles sont refusées et le client applique les délais de quota existants sur les lectures suivantes.

## Liquid

`issue.blocked_by` est toujours une liste. Chaque entrée connue expose `id`, `identifier` et `state`. Les références terminées sont encore disponibles lorsqu’un ticket devient éligible.
