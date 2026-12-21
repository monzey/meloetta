# Contract: Adaptateur tracker GitHub Projects (`github_project`)

**Feature**: [spec.md](spec.md) · **Symphony**: [§5.3.1, §10.5, §11.1–11.5](../../../SPEC.md)
**Date**: 2026-12-19

## 1. Exemple de configuration `WORKFLOW.md`

```yaml
---
tracker:
  kind: github_project
  provider:
    owner: monzey
    # owner_type: user          # optionnel : user | organization (auto si omis)
    project_number: 3
    repository: monzey/rotom
    token: $MELOETTA_GITHUB_TOKEN
    status_field: Status        # optionnel, défaut "Status"
    priority_field: Priority    # optionnel
    # priority_values:          # optionnel, surcharge la table par défaut
    #   critique: 1
    #   haute: 2
  active_states: [Todo, In Progress]
  terminal_states: [Done, Cancelled]
  required_labels: []           # optionnel (défaut [])

github_publish:
  base: main
  review:
    status: In Review           # remplace `label` pour github_project
    workflow: ci.yml
  blocked:
    status: Blocked             # remplace `label` pour github_project
    comment: true
---
```

## 2. Opérations du trait `Tracker`

### `issues_by_states(states, routing)`
1. Si `states` est vide → retourne `Ok(vec![])` sans appel réseau.
2. Résout les métadonnées du projet (`project_id`, `status_field_id`, options du champ `status_field`, et `priority_field` si configuré) via GraphQL. Si le projet ou le champ `status_field` est introuvable ou n’est pas un champ `SingleSelect`, retourne une erreur `invalid_tracker_config` / `tracker_response`.
3. Pagine `projectV2.items(first: 100, after: $cursor)` jusqu’à `hasNextPage == false`, avec contrôle d’intégrité des curseurs (curseur non vide et non répété).
4. Filtre les items non archivés dont `content` est une `Issue` du dépôt `tracker.provider.repository` et dont la valeur normalisée du champ `status_field` appartient à `states`.
5. Pour les items dans `routing.active_states` (hors `terminal_states`), ouverts (`OPEN`) et portant tous les `routing.required_labels`, lit les dépendances REST `blocked_by` et calcule `dispatchable`. Les issues fermées (`CLOSED`) placées dans une colonne active sont normalisées avec `dispatchable = false`.
6. Retourne le résultat atomiquement (aucune liste partielle en cas d’erreur).

### `refresh(ticket, routing)`
1. Valide `ticket.id` (non blanc) et `native_ref` (`number`, `issue_id`, `project_item_id`).
2. Interroge `node(id: $itemId)` en GraphQL (`... on ProjectV2Item`).
3. Si le nœud est `null`, archivé, n’est plus rattaché au même projet (`project.id`), n’est plus une `Issue` du dépôt cible ou ne correspond plus à `native_ref.issue_id`, retourne `Ok(None)` (omission propre, Symphony §11.1).
4. Sinon, recalcule l’état, la priorité, les labels, les dépendances `blocked_by` (si actif et routable) et `dispatchable`, puis retourne `Ok(Some(ticket))`.

### `issue_by_identifier(identifier, routing)`
- Parse `GH-<number>` (insensible à la casse), recherche l’item correspondant au dépôt cible dans le projet (ou retourne `Ok(None)` s’il n’est pas présent sur le tableau).

## 3. Contrats GraphQL (lecture & mutation)

### Lecture des métadonnées et items
- Endpoint : `POST https://api.github.com/graphql` (surchargeable en test via `with_api`).
- Résolution du propriétaire :
  - `owner_type: organization` → `organization(login: $owner) { projectV2(number: $number) { ... } }`
  - `owner_type: user` → `user(login: $owner) { projectV2(number: $number) { ... } }`
  - `owner_type` omis → interroge `organization` et `user` et retient la branche non nulle (erreur si les deux sont nulles).
- Champs récupérés sur chaque `ProjectV2Item` : `id`, `isArchived`, `project { id }`, `fieldValueByName(name: $statusField)` (`... on ProjectV2ItemFieldSingleSelectValue { name optionId }`), `fieldValueByName(name: $priorityField)` (optionnel : `SingleSelectValue { name }`, `TextValue { text }`, `NumberValue { number }`), et `content { __typename ... on Issue { databaseId number title body state url createdAt updatedAt repository { nameWithOwner } labels(first: 100) { nodes { name } } } }`.

### Mutation de statut (`github_handoff` et `report_blocked`)
1. **Préconditions `github_handoff` (`review.status`)** : contrairement au profil `github` qui vérifie la présence de `review.label` sur l’issue, le profil `github_project` vérifie que l’issue est ouverte (`state == "open"`), que son identifiant numérique correspond à `native_ref.issue_id`, et que l’item du projet (`node(id: $itemId)`) existe, n’est pas archivé et n’est pas dans un état terminal (il doit être soit dans un état actif, soit déjà dans `review.status` lors d’un rejeu idempotent). Si la PR est déjà prête et l’item déjà sur `review.status`, le rejeu réussit sans nouvelle mutation. Pour `ready_reviews`, une PR prête dont l’item du tableau est revenu dans un état actif reste éligible à la reprise.
2. Lit l’item courant (`node(id: $itemId)`) et les options courantes du champ `status_field` sur le projet (`node(id: $projectId)`).
3. Vérifie que la colonne cible (`review.status` ou `blocked.status`) existe dans les options du champ `SingleSelect` (comparaison trim + lowercase) et récupère son `optionId`.
4. Si l’item a déjà cette valeur de statut → succès idempotent sans mutation.
5. Sinon, exécute :
   ```graphql
   mutation($projectId: ID!, $itemId: ID!, $fieldId: ID!, $optionId: String!) {
     updateProjectV2ItemFieldValue(input: {
       projectId: $projectId
       itemId: $itemId
       fieldId: $fieldId
       value: { singleSelectOptionId: $optionId }
     }) {
       projectV2Item { id }
     }
   }
   ```
6. Vérifie que `updateProjectV2ItemFieldValue.projectV2Item.id == itemId`.

## 4. Permissions minimales des jetons

| Usage | Variable | Permissions minimales |
| --- | --- | --- |
| Lecture du tableau + dépendances | `tracker.provider.token` (ex. `MELOETTA_GITHUB_TOKEN`) | `Projects: Read` (compte/org) + `Issues: Read` (dépôt cible) |
| Publication PR seule | `MELOETTA_GITHUB_PUBLISH_TOKEN` | `Contents: Read and write`, `Pull requests: Read and write` |
| Revue (`review.status` + CI) | `MELOETTA_GITHUB_PUBLISH_TOKEN` | + `Actions: Read`, `Projects: Read and write` |
| Blocage (`blocked.status`) | `MELOETTA_GITHUB_PUBLISH_TOKEN` | + `Projects: Read and write` (+ `Issues: Read and write` uniquement si `blocked.comment: true`) |

## 5. Diagnostics et correspondance Symphony §11.4

| Forme publique | Catégorie Symphony | Cause |
| --- | --- | --- |
| `unsupported tracker kind` | `unsupported_tracker_kind` | `tracker.kind` hors `{github, github_project}`. |
| `GitHub Project tracker requires ...` / `review.label is not supported with github_project` / `review.status must not be an active or terminal state` / `blocked.status must not be an active or terminal state` | `invalid_tracker_config` | Configuration YAML invalide ou incohérente. |
| `tracker credential is missing` | `missing_tracker_secret` | Variable `$VAR` absente ou blanche. |
| `GitHub Project not found` / `GitHub Project status field not found` / `status option not found` | `tracker_status` | Projet, champ `Status` ou colonne cible introuvable (ou permissions insuffisantes). |
| `GitHub rate limit still active` / `GitHub GraphQL rate limited` | `tracker_rate_limited` | Quota primaire ou secondaire atteint. |
| `GitHub Project pagination loop` / `invalid GitHub Project pagination cursor` | `tracker_pagination` | Curseur vide ou répété. |
| `invalid GitHub Project GraphQL response` / `GitHub returned an invalid project item` | `tracker_response` | Payload GraphQL manquant, mal typé ou erreur GraphQL applicative. |
| `GitHub request failed` | `tracker_request` | Erreur réseau / délai dépassé. |
