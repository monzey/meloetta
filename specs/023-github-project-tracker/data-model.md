# Data Model: Adaptateur tracker GitHub Projects

**Feature**: [spec.md](spec.md) · **Research**: [research.md](research.md)
**Date**: 2026-12-19

## 1. Configuration du tracker (`WORKFLOW.md`)

### `TrackerKind`

| Valeur YAML (`tracker.kind`) | Description |
| --- | --- |
| `github` | Adaptateur historique GitHub Issues REST (inchangé). |
| `github_project` | Nouvel adaptateur GitHub Projects v2 GraphQL + dépendances REST. |

### `TrackerProviderConfig` (variante selon `tracker.kind`)

#### Variante `GitHub` (`kind: github`)
Identique au contrat existant :
- `repository`: `owner/repository` (obligatoire)
- `token`: `$VAR` (obligatoire)
- `extra`: `BTreeMap<String, Value>` (clés inconnues préservées)

#### Variante `GitHubProject` (`kind: github_project`)

| Champ | Type | Obligatoire | Défaut | Validation |
| --- | --- | --- | --- | --- |
| `owner` | `String` | Oui | — | Segment GitHub valide (ASCII alphanumérique + `-_.`, hors `.` et `..`, sans `/`). |
| `owner_type` | `Option<OwnerType>` | Non | `None` (auto-résolution `organization` / `user`) | Si présent : `user` ou `organization` (exact). |
| `project_number` | `u64` | Oui | — | Entier strictement positif (`>= 1`). |
| `repository` | `String` | Oui | — | Format `owner/repository` valide (filtre le dépôt d’issues cible du workflow). |
| `token` | `String` | Oui | — | Référence `$VAR` valide ; valeur non blanche à la résolution. |
| `status_field` | `String` | Non | `"Status"` | Non blanc, sur une ligne. |
| `priority_field` | `Option<String>` | Non | `None` | Si présent : non blanc, sur une ligne. |
| `priority_values` | `BTreeMap<String, i64>` | Non | `{}` | Clés non blanches (normalisées trim + lowercase) ; valeurs dans `1..=4`. |
| `extra` | `BTreeMap<String, Value>` | — | `{}` | Clés supplémentaires préservées (Symphony §5.3.1). |

### États et labels (`TrackerSettings`)

| Champ | `kind: github` | `kind: github_project` |
| --- | --- | --- |
| `active_states` | Défaut `[open]`, seule valeur autorisée `[open]`. | **Obligatoire**, liste non vide après normalisation (trim + lowercase + déduplication). |
| `terminal_states` | Défaut `[closed]`, seule valeur autorisée `[closed]`. | **Obligatoire**, liste non vide, disjointe de `active_states`. |
| `required_labels` | **Obligatoire** et non vide (durcissement historique). | **Optionnel** (défaut `[]`). S’il est renseigné, chaque label doit être non blanc. |

### `tracker.scope()` et `tracker.issue_repository()`

- `tracker.scope()` (identité de périmètre pour coordination multi-workflows, observabilité et reprise) :
  - `github` → `<repository>` (ex. `monzey/meloetta`)
  - `github_project` → `github_project:<owner>/<project_number>/<repository>` (ex. `github_project:monzey/3/monzey/rotom`)
- `tracker.issue_repository()` (dépôt contenant les issues ciblées par le workflow) :
  - `github` → `<repository>`
  - `github_project` → `<repository>`
  - Utilisé comme dépôt par défaut de `github_publish.repository` et pour les opérations REST sur l’issue (dépendances `blocked_by`, commentaires de blocage, vérification d’issue).

---

## 2. Publication, revue et blocage (`github_publish`)

### `GitHubReviewSettings`

| Champ | `kind: github` | `kind: github_project` |
| --- | --- | --- |
| `workflow` | Obligatoire (`.yml` / `.yaml`) | Obligatoire (`.yml` / `.yaml`) |
| `label` | Obligatoire, présent dans `required_labels` | **Interdit** (erreur `invalid_tracker_config`) |
| `status` | **Interdit** (erreur `invalid_tracker_config`) | Obligatoire, non blanc sur une ligne, absent de `active_states` et `terminal_states` |

### `GitHubBlockedSettings`

| Champ | `kind: github` | `kind: github_project` |
| --- | --- | --- |
| `comment` | Booléen optionnel (défaut `false`) | Booléen optionnel (défaut `false`) |
| `label` | Optionnel, distinct de `required_labels` | **Interdit** (erreur `invalid_tracker_config`) |
| `status` | **Interdit** (erreur `invalid_tracker_config`) | Optionnel, non blanc sur une ligne, absent de `active_states` et `terminal_states` |

---

## 3. Entité normalisée `Ticket` (pour `github_project`)

| Champ `Ticket` | Source GitHub Projects v2 | Règle de normalisation |
| --- | --- | --- |
| `id` | `ProjectV2Item.id` | Chaîne non vide (ex. `PVTI_lADO...`). Identité opaque de dispatch et de rafraîchissement. |
| `identifier` | `Issue.number` | `GH-<number>` (unique dans le workflow grâce au filtre `repository`). |
| `title` | `Issue.title` | Requis et non blanc. |
| `description` | `Issue.body` | `Option<String>` (`None` si absent/nul). |
| `state` | Valeur du champ `status_field` (`ProjectV2ItemFieldSingleSelectValue.name`) | Orthographe GitHub préservée ; comparaisons trim + lowercase. |
| `priority` | Valeur du champ `priority_field` (optionnel) | `priority_values` puis table par défaut (`p0`/`urgent`/`1` → 1, `p1`/`high`/`2` → 2, `p2`/`medium`/`3` → 3, `p3`/`low`/`4` → 4) ; sinon `None`. |
| `url` | `Issue.url` | `Option<String>` |
| `labels` | `Issue.labels.nodes[].name` | Trim, lowercase, suppression des vides, triés, dédupliqués. |
| `blocked_by` | REST `GET /repos/{owner}/{repo}/issues/{number}/dependencies/blocked_by` | Lu uniquement pour les issues actives ouvertes satisfaisant `required_labels` ; même normalisation que `github`. |
| `dispatchable` | Dérivé par l’adaptateur | `true` ssi `Issue.state == "OPEN"` et aucun bloqueur non terminal (pour les tickets actifs) ; `false` sinon. |
| `created_at` / `updated_at` | `Issue.createdAt` / `Issue.updatedAt` | Conservé si RFC 3339 valide, sinon `None`. |
| `branch_name` / `assignee_id` | — | `None` |
| `native_ref` | Objet JSON non secret | `{"number": u64, "issue_id": u64, "repository": String, "project_id": String, "project_item_id": String, "status_field_id": String}` |

### Règles d’exclusion à la lecture (`issues_by_states` et `refresh`)

Un item de projet est **ignoré** (ou omis au `refresh`) si l’une de ces conditions est vraie :
- `isArchived == true` ;
- `content` est absent ou n’est pas une `Issue` (`DraftIssue`, `PullRequest`) ;
- `content.repository.nameWithOwner` ne correspond pas (insensible à la casse) à `tracker.provider.repository` ;
- la valeur du champ `status_field` est absente ou ne correspond pas aux états demandés (dans `issues_by_states`).

Un item est **malformé** (erreur `tracker_response`) si `id`, `content.databaseId` (`issue_id`), `content.number`, `content.title` ou le champ `status_field` demandé sur le projet est absent/invalide.

---

## 4. Cycle de vie des transitions d’état

```text
[Colonne active, ex: Todo / In Progress]
   │
   ├─(démarrage tentative)──► aucune transition automatique (reste dans la colonne active)
   │
   ├─(github_handoff réussi)──► PR prête + mutation Status -> review.status (ex: In Review)
   │                                │
   │                                └─(humain déplace vers colonne active)──► reprise auto avec retours
   │
   ├─(échec définitif + blocked.status)──► mutation Status -> blocked.status (ex: Blocked)
   │                                       + commentaire optionnel si blocked.comment == true
   │
   └─(humain/merge déplace vers terminal_states, ex: Done)──► arrêt tentative + nettoyage workspace
```
