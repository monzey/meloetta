# Modèle de données — Fil d’activité en direct et détail Git

## 1. Étape d’activité (`ActivityStep`)

Représente une étape normalisée agnostique de l’agent dans `src/agent.rs`.

| Champ | Type | Contraintes |
| --- | --- | --- |
| `kind` | `ActivityKind` (`"command"` \| `"file"` \| `"tool"` \| `"message"` \| `"thinking"` \| `"lifecycle"`) | Obligatoire, sérialisé en `snake_case`. |
| `summary` | `String` | Obligatoire, non vide, normalisé sur une ligne, secrets masqués, longueur <= 200 caractères Unicode. |
| `status` | `Option<ActivityStatus>` (`"running"` \| `"completed"` \| `"failed"` \| `null`) | Optionnel, sérialisé en `snake_case` ou `null`. |
| `at` | `String` | Obligatoire, horodatage UTC RFC 3339. |

## 2. Ticket projeté (`Issue`)

Conservé en mémoire dans `Dashboard.issues` par `issue_id`.

| Champ | Exposé dans `/api/v1/state` & SSE | Exposé dans `/api/v1/{identifier}` | Contraintes |
| --- | --- | --- | --- |
| `issue_id` | Oui | Oui | Identifiant interne stable. |
| `issue_identifier` | Oui | Oui | Identifiant lisible (ex. `GH-40`). |
| `issue_title` | Oui | Oui | Titre du ticket (mis à jour sur rafraîchissement tracker). |
| `issue_url` | Oui | Oui | URL publique http/https sans identifiants ni query/fragment, ou `null`. |
| `last_event` | Oui | Oui | Dernier horodatage `{ event, at, reason }`. |
| `last_result` | Oui | Oui | Dernier résultat `{ event, at, reason }` ou `null`. |
| `review` | Oui | Oui | État PR/CI `{ pull_url, commit, awaiting_review, ci }` ou `null`. |
| `current_activity` | Oui | Oui | Dernière `ActivityStep` enregistrée ou `null`. |
| `activity` | Non | Oui | Tampon circulaire (`VecDeque<ActivityStep>`) borné à 50 éléments maximum, ordre chronologique (du plus ancien au plus récent). |
| `last_turn_summary` | Non | Oui | Dernier compte rendu de fin de tour sanitizé (<= 2 000 caractères Unicode) ou `null`. |
| `workspace` | Non (interne) | Non (sert à calculer `git`) | Référence interne `Option<Workspaces>` jamais exposée en JSON. |

## 3. Aperçu Git en lecture seule (`GitOverview`)

Calculé à la demande dans `Workspaces::git_overview` pour `GET /api/v1/{identifier}` ; vaut `null` si la copie n’existe pas, est en cours de préparation, est en cours de nettoyage, n’appartient pas au ticket ou échoue au contrôle de sûreté.

| Champ | Type | Contraintes |
| --- | --- | --- |
| `branch` | `Option<String>` | Nom court de la branche courante, ou `null` si `HEAD` détaché. |
| `head_sha` | `String` | SHA complet de `HEAD` (40 caractères hexadécimaux). |
| `head_short_sha` | `String` | SHA abrégé de `HEAD`. |
| `base_ref` | `Option<String>` | Référence de base utilisée pour les commits en avance (ex. `origin/main`), ou `null` si introuvable. |
| `commits_ahead` | `Vec<GitCommit>` | Borné à 20 commits maximum (`{ sha, subject }`, `subject` <= 200 caractères). |
| `commits_ahead_total` | `usize` | Nombre total de commits en avance sur `base_ref` (0 si `base_ref` absent). |
| `files` | `Vec<GitFileChange>` | Borné à 50 entrées maximum (`{ path, status, additions, deletions }`). `path` strictement relatif (aucun chemin absolu ni `..`). |
| `files_total` | `usize` | Nombre total de fichiers touchés dans la copie. |
| `dirty` | `bool` | `true` si `files_total > 0`. |

### Valeurs de `GitFileChange.status`

- `"added"` : fichier ajouté à l’index
- `"modified"` : fichier modifié
- `"deleted"` : fichier supprimé
- `"renamed"` : fichier renommé
- `"copied"` : fichier copié
- `"untracked"` : fichier non suivi
- `"unmerged"` : fichier en conflit

## 4. Transitions d’état clés

- **Lancement / Bascule** : `Orchestrator::start` enregistre le `Workspaces` du ticket, met à jour `issue_title`, ajoute une étape `lifecycle` (« Tentative lancée (Agent) » ou « Bascule d’agent : AgentA → AgentB »).
- **Activité d’agent** : `SessionEvent::Activity { key, step: Some(step), turn_summary }` ajoute `step` au tampon borné (50 max, déduplication consécutive sur `(kind, summary, status)`), met à jour `current_activity` et met à jour `last_turn_summary` si `turn_summary` est présent.
- **Métriques** : `SessionEvent::Metrics` met à jour `last_event` et les compteurs sans écraser `current_activity` ni polluer le tampon d’activité.
- **Publication / CI / Relance / Issue finale** : `Dashboard::observe` et `Dashboard::record` enregistrent les étapes `lifecycle` correspondantes ; un changement de portée (`retain_active` / `forget`) supprime l’entrée entière et libère son tampon.
