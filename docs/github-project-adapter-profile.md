# Profil de l’adaptateur GitHub Projects

Ce profil décrit le contrat de Meloetta pour GitHub Projects v2 selon
[Symphony §11.2–11.4](../SPEC.md#112-adapter-responsibilities). Les outils de
publication, de remise en revue et de signalement de blocage par colonne
`Status` sont des extensions optionnelles du
[§10.5](../SPEC.md#105-approval-tool-calls-and-user-input-policy).
Les règles de branches de `github_publish`, la préparation à la demande et les
erreurs associées sont celles du
[profil GitHub](github-adapter-profile.md).

## Configuration et périmètre

| Clé dans WORKFLOW.md | Valeur et défaut |
| --- | --- |
| `tracker.kind` | Obligatoire : `github_project`, avec cette casse. |
| `tracker.provider.owner` | Obligatoire, sans défaut. Login utilisateur ou organisation GitHub propriétaire du tableau. |
| `tracker.provider.owner_type` | Optionnel : `user` ou `organization`. Résolu automatiquement si omis. |
| `tracker.provider.project_number` | Obligatoire, entier strictement positif (`>= 1`). |
| `tracker.provider.repository` | Obligatoire, format `owner/repository`. Filtre les issues du dépôt cible pour ce workflow. |
| `tracker.provider.assignee` | Facultatif, aucun filtre par défaut. Login littéral non secret, par exemple `monzey`. Après suppression des espaces périphériques, seules les chaînes non vides de lettres et chiffres ASCII ou de tirets sont acceptées. Ni `@`, ni `$VAR`, ni `null`. Normalisé en minuscules ASCII. |
| `tracker.provider.token` | Obligatoire, référence `$VAR`. Résolu côté hôte et retiré de l’environnement des agents et hooks. |
| `tracker.provider.status_field` | Optionnel, défaut `Status`. Champ `SingleSelect` utilisé comme état Symphony. |
| `tracker.provider.priority_field` | Optionnel. Champ de priorité (`SingleSelect`, `Text` ou `Number`). |
| `tracker.provider.priority_values` | Optionnel. Table `clé -> 1..4` surchargeant la correspondance par défaut. |
| `tracker.active_states`, `tracker.terminal_states` | Obligatoires, non vides et disjoints après trim, conversion en minuscules et déduplication. |
| `tracker.required_labels` | Optionnel (défaut `[]`). Filtre additionnel de labels d’issue s’il est renseigné. |

Les clés supplémentaires de `tracker.provider` sont préservées au chargement.
Le périmètre interne (`tracker.scope()`) prend la forme
`github_project:<owner>/<project_number>/<repository>`, ce qui permet à
plusieurs workflows de partager un même tableau central sur des dépôts distincts
sans collision ni fausse ambiguïté.

### Permissions minimales des jetons

| Usage | Variable | Permissions minimales |
| --- | --- | --- |
| Lecture du tableau + dépendances | `tracker.provider.token` | `Projects: Read` (compte/org) + `Issues: Read` (dépôt cible) |
| Publication PR seule | `MELOETTA_GITHUB_PUBLISH_TOKEN` | `Contents: Read and write`, `Pull requests: Read and write` |
| Revue (`github_publish.review.status`) | `MELOETTA_GITHUB_PUBLISH_TOKEN` | + `Actions: Read`, `Projects: Read and write` |
| Blocage (`github_publish.blocked.status`) | `MELOETTA_GITHUB_PUBLISH_TOKEN` | + `Projects: Read and write` (+ `Issues: Read and write` si `blocked.comment: true`) |

## Lectures, pagination et quotas

- La lecture du tableau interroge `POST https://api.github.com/graphql` et
  pagine `projectV2.items(first: 100, after: $cursor)` jusqu’à
  `hasNextPage == false`. Un curseur vide ou répété provoque une erreur
  atomique.
- Le rafraîchissement direct interroge `node(id: $itemId)` sur l’ID d’item de
  projet (`PVTI_...`). Un item absent, archivé, retiré du projet ou hors dépôt
  cible est omis (`None`), conformément à Symphony §11.1.
- Les dépendances natives `blocked_by` utilisent l’API REST
  `GET /repos/{owner}/{repo}/issues/{number}/dependencies/blocked_by` pour les
  seules issues actives ouvertes satisfaisant `required_labels`, avec repli sur
  `501` en première page. Un bloqueur est terminal lorsque son état REST est
  `closed` (insensible à la casse).
- Les requêtes sont sérialisées par client (timeout 10 s), respectent `429`,
  `Retry-After`, `X-RateLimit-Remaining: 0` ainsi que les signaux GraphQL de
  limite primaire ou secondaire (`RATE_LIMITED`, `secondary rate limit`).

## Pièces jointes du ticket

La pagination du tableau et le rafraîchissement d’un item ne demandent pas
`bodyHTML` et ne téléchargent rien. À la préparation d’une tentative, une
requête GraphQL distincte lit `repository.issue.bodyHTML` afin de résoudre les
assets privés du corps. Les commentaires d’issue sont lus par la même API REST
que le profil GitHub, au plus trois pages, et partagent le plafond du corps.
Le même client REST lit ensuite les artifacts de l’issue du dépôt configuré
(`embedded_html`, `generic`, `plan`) dans le budget restant. Les fichiers
`.html` et `.htm` sont lus comme du texte.
Les plafonds, la liste d’hôtes, les releases, les liens bruts, les fichiers
`user-attachments`, la validation des images, PDF et textes, l’exclusion Git et
l’exposition aux agents sont ceux du
[profil GitHub](github-adapter-profile.md#pièces-jointes-du-ticket).

## Normalisation d’un élément

À chaque lecture, y compris par identifiant, le filtre compare `Issue.assignees.nodes[].login`
sans tenir compte de la casse. Une correspondance suffit, même en cas
d’affectation multiple. Sans correspondance (liste absente ou vide comprise),
le ticket reste visible avec `dispatchable=false`, sans lecture des dépendances.
La réconciliation et les reprises utilisent ce résultat actualisé.
Le champ singulier `assignee_id` reste nul.

| Champ | Règle |
| --- | --- |
| `id`, `identifier` | `ProjectV2Item.id` (`PVTI_...`) comme identité opaque de dispatch ; `GH-<number>` comme identifiant canonique dans le dépôt cible. |
| `native_ref` | Objet JSON non secret : `{"number", "issue_id", "repository", "project_id", "project_item_id", "status_field_id"}`. |
| `state` | Nom de la valeur courante du champ `status_field` (orthographe GitHub préservée, comparaisons trim + lowercase). |
| `priority` | Si `priority_field` est configuré : `priority_values` puis table par défaut insensible à la casse (`p0`/`urgent`/`1` → 1, `p1`/`high`/`2` → 2, `p2`/`medium`/`3` → 3, `p3`/`low`/`4` → 4) ; sinon `null`. |
| `dispatchable` | `true` si le filtre d’affectation est satisfait, que l’issue sous-jacente est `OPEN` et qu’aucun bloqueur REST n’est ouvert ; `false` sinon. |
| Éléments ignorés | Brouillons (`DraftIssue`), pull requests, items archivés, issues d’autres dépôts et items sans valeur de statut. |

## Transitions de statut (`review.status` et `blocked.status`)

Sur `tracker.kind: github_project`, la remise en revue et le blocage pilotent
exclusivement la colonne `Status` du tableau (`review.label` et `blocked.label`
sont rejetés) :

- **Aucune transition au démarrage** : le service ne déplace pas la carte au
  lancement d’une tentative (Symphony §1, §11.5).
- **`github_handoff`** : vérifie la PR, la fusionnabilité, la CI, l’issue
  ouverte (`native_ref.issue_id`) et l’item actif non terminal ; marque la PR
  prête pour revue puis applique `updateProjectV2ItemFieldValue` vers
  `github_publish.review.status` (hors `active_states` et `terminal_states`).
  Le rejeu sur le même commit est idempotent.
- **`report_blocked`** : déplace la carte vers `github_publish.blocked.status`
  (hors `active_states` et `terminal_states`) de façon idempotente et publie un
  commentaire si `blocked.comment: true`.

## Diagnostics Symphony §11.4

| Forme publique | Catégorie stable |
| --- | --- |
| `expected GitHub tracker (\`github\` or \`github_project\`)` | `unsupported_tracker_kind` |
| `GitHub Project tracker requires ...` / `review.label is not supported with github_project` / `review.status must not be an active or terminal state` / `blocked.status must not be an active or terminal state` | `invalid_tracker_config` |
| `tracker credential is missing` | `missing_tracker_secret` |
| `GitHub Project not found` / `GitHub Project status field not found` / `status option not found: ...` | `tracker_status` |
| `GitHub GraphQL rate limited` / `GitHub rate limit still active` | `tracker_rate_limited` |
| `GitHub Project pagination loop` / `invalid GitHub Project pagination cursor` | `tracker_pagination` |
| `invalid GitHub Project GraphQL response` / `GitHub returned an invalid project item` | `tracker_response` |
| `GitHub request failed` | `tracker_request` |

Voir les [sources de l’adaptateur](../src/adapters/github/project.rs), la
[configuration](../src/workflow.rs) et la
[publication](../src/adapters/github/publish.rs).
