# Phase 0 Research: Adaptateur tracker GitHub Projects

**Feature**: [spec.md](spec.md)
**Date**: 2026-12-19

## Décisions techniques

### 1. API GitHub Projects v2 et transport HTTP

- **Decision**: Utiliser l’API GraphQL officielle de GitHub (`POST https://api.github.com/graphql`) via `reqwest` (déjà présent dans `Cargo.toml`) pour la lecture du projet, la pagination des items, le rafraîchissement par `node(id: ...)`, et la mutation `updateProjectV2ItemFieldValue`. Conserver l’API REST existante (`/repos/{owner}/{repo}/issues/{number}/dependencies/blocked_by`) pour la lecture des dépendances natives d’issues.
- **Rationale**: GitHub Projects v2 n’est exposé qu’en GraphQL pour la lecture et la mise à jour des champs personnalisés (`Status`, `Priority`). Aucune nouvelle dépendance Cargo n’est nécessaire ; `src/adapters/github/publish/review.rs` utilise déjà `POST /graphql` sur `reqwest`. Les dépendances natives « bloquée par » sont déjà implémentées et testées en REST dans `src/adapters/github.rs` (avec gestion des quotas et du repli `501`).
- **Alternatives considered**:
  - Utiliser `gh project` en sous-processus : rejeté (dépendance externe, moins testable, gestion fine des quotas et pagination moins fiable, non conforme à la posture HTTP contrôlée de `src/adapters/github.rs`).
  - Ajouter une crate client GraphQL (`cynic`, `graphql_client`) : rejeté (principe de sobriété des dépendances de la constitution ; 3 requêtes et 1 mutation suffisent en JSON `serde_json` comme dans `review.rs`).

### 2. Résolution du propriétaire du tableau (utilisateur vs organisation)

- **Decision**: Exposer `tracker.provider.owner` (login GitHub) et `tracker.provider.project_number` (entier `>= 1`), avec un champ optionnel `tracker.provider.owner_type` (`user` | `organization`). Quand `owner_type` est omis, la requête de métadonnées du projet interroge `organization(login: $owner)` et `user(login: $owner)` dans la même requête GraphQL (ou résout le nœud non nul) afin de fonctionner de manière transparente pour les comptes personnels comme pour les organisations, sans double aller-retour.
- **Rationale**: Dans le schéma GraphQL GitHub, `organization` et `user` sont deux champs racine distincts. En demandant les deux dans une requête unique (en tolérant l’erreur `NOT_FOUND` sur la branche absente si l’autre branche retourne un `projectV2` valide), l’utilisateur n’a pas à configurer de champ technique supplémentaire tout en pouvant le préciser si besoin.
- **Alternatives considered**:
  - Exiger `owner_type` dans tous les workflows : rejeté comme obligatoire car source de friction inutile, mais conservé en option explicite pour lever toute ambiguïté.
  - Exiger un ID GraphQL opaque `PVT_kwDO...` dans `WORKFLOW.md` : rejeté (illisible pour un humain, contraire à l’ergonomie de `WORKFLOW.md`).

### 3. Identité stable (`id`), identifiant canonique (`identifier`) et `native_ref`

- **Decision**:
  - `Ticket.id` = ID GraphQL global de l’élément de projet (`ProjectV2Item.id`, ex. `PVTI_lADO...`), conforme à Symphony §4.1.1 (*opaque dispatch identity*).
  - `Ticket.identifier` = `GH-<number>` (unique dans le workflow puisque `tracker.provider.repository` filtre un dépôt unique).
  - `Ticket.native_ref` = objet JSON non secret :
    ```json
    {
      "number": 42,
      "issue_id": 123456789,
      "repository": "owner/repo",
      "project_id": "PVT_...",
      "project_item_id": "PVTI_...",
      "status_field_id": "PVTSSF_..."
    }
    ```
- **Rationale**:
  - Permet à `refresh(ticket)` de requêter directement `node(id: $itemId)` en GraphQL sans reparcourir tout le projet, et de détecter proprement la suppression/archivage de la carte (omission, Symphony §11.1).
  - Corrige le couplage identifié dans `src/adapters/github/publish/review.rs:699` et `src/adapters/github/publish/blocked.rs:32` qui comparaient `data["id"]` (ID numérique REST d’issue) à `ticket.id`. Un helper `ticket_issue_id(ticket)` lira `native_ref["issue_id"]` en priorité et se repliera sur `ticket.id` pour le tracker `github` historique.
  - Donne à `Publisher` toutes les clés nécessaires pour exécuter `updateProjectV2ItemFieldValue` sans ré-interroger le projet à chaque fois (tout en résolvant l’`optionId` de la colonne cible depuis la définition courante du champ `Status` pour tolérer les renommages/modifications de colonnes).
- **Alternatives considered**:
  - Mettre l’ID numérique d’issue dans `Ticket.id` : rejeté car `refresh` devrait scanner tout le tableau pour retrouver l’item, et l’identité d’un item de board est nativement `PVTI_...`.

### 4. Pagination, filtrage et gestion des quotas sur `projectV2.items`

- **Decision**:
  - `issues_by_states(states, routing)` pagine `projectV2.items(first: 100, after: $cursor)` avec suivi strict des curseurs (rejet de curseur vide ou déjà vu, même invariant que `review.rs`), filtre localement :
    1. `isArchived == false` ;
    2. `content.__typename == "Issue"` et `content.repository.nameWithOwner` égal (insensible à la casse) à `tracker.provider.repository` ;
    3. valeur du champ de statut configuré (défaut `Status`, type `ProjectV2ItemFieldSingleSelectValue`) correspondant (insensible à la casse, trim) à l’un des `states` demandés ;
    4. `dispatchable` : `false` si `content.state != "OPEN"` ou si une dépendance `blocked_by` est active (pour les tickets actifs portant `required_labels`).
  - Les limites de débit GraphQL (`429`, `Retry-After`, `X-RateLimit-Remaining: 0`, corps `403`/`200` signalant un rate limit secondaire ou `RATE_LIMITED` dans `errors[].type`) réutilisent la même logique de délai et de sérialisation de requêtes que `src/adapters/github.rs`.
- **Rationale**: L’API GraphQL `projectV2.items` ne permet pas de filtrer côté serveur par valeur de champ `Status` ni par dépôt. Paginer par pages de 100 items et filtrer côté client garantit une vue atomique et complète (Symphony §11.1). Pour éviter un surcoût de requêtes REST, les dépendances `blocked_by` ne sont lues que pour les issues actives du dépôt cible qui satisfont `required_labels` et sont ouvertes.
- **Alternatives considered**:
  - Utiliser `search(type: ISSUE, query: "project:...")` : rejeté car la recherche GitHub est soumise à des quotas beaucoup plus stricts (30 req/min), plafonnée à 1 000 résultats, et ne retourne pas directement les champs personnalisés du projet sans requêtes supplémentaires.

### 5. Découplage de `TrackerSettings`, `WorkflowTracker` et multi-workflows

- **Decision**:
  - Remplacer `TrackerSettings { kind: String, provider: Provider, ... }` par une configuration typée qui préserve les clés inconnues de `tracker.provider` dans `extra` tout en validant selon `kind` (`github` vs `github_project`).
  - Introduire une enum `WorkflowTracker` (`GitHub(GitHub)` | `GitHubProject(GitHubProject)`) implémentant le trait `Tracker`, sur le même modèle que `WorkflowAgents` dans `src/main.rs`.
  - Définir `tracker.scope()` de façon canonique et distincte par tracker :
    - `github` : `<owner>/<repository>` (inchangé, rétrocompatible avec `.meloetta-observability-*.json` et `.meloetta-recovery-*.json`).
    - `github_project` : `github_project:<owner>/<project_number>/<repository>` (unique par couple tableau + dépôt cible, donc deux workflows sur le même tableau mais deux dépôts distincts ont des scopes différents et ne déclenchent pas de fausse ambiguïté, tandis que deux workflows sur le même tableau et le même dépôt partagent le même scope et bénéficient de la détection d’ambiguïté existante !).
- **Rationale**: Réutilise intégralement la logique de coordination multi-workflows (`src/orchestrator/coordination.rs`) et les clés de persistance (`.meloetta-recovery-*`, `.meloetta-observability-*`) sans changement de format ni fausse collision entre dépôts d’un même tableau.
- **Alternatives considered**:
  - Utiliser uniquement `github_project:<owner>/<project_number>` comme scope : rejeté car deux workflows filtrant deux dépôts différents sur un même tableau seraient considérés comme surveillant le même scope, ce qui complexifierait la coordination et risquerait des faux positifs d’ambiguïté si deux issues portent le même `GH-N`.

### 6. Transitions de statut (`github_handoff` et `report_blocked`)

- **Decision**:
  - Étendre `GitHubReviewSettings` et `GitHubBlockedSettings` dans `src/workflow.rs` pour accepter :
    - avec `kind: github` : `review.label` (requis) + `review.workflow` (requis) ; `blocked.label` (optionnel) + `blocked.comment` (optionnel). Les clés `review.status` et `blocked.status` sont rejetées.
    - avec `kind: github_project` : `review.status` (requis, absent de `active_states` et `terminal_states`) + `review.workflow` (requis) ; `blocked.status` (optionnel, absent de `active_states`) + `blocked.comment` (optionnel). Les clés `review.label` et `blocked.label` sont rejetées.
  - Dans `Publisher`, injecter une cible optionnelle `ProjectTransitionTarget` (ou passer par les champs de `native_ref` + le client GraphQL existant de `Publisher`) :
    - `github_handoff` : après passage de la PR prête pour revue, résoudre l’`optionId` de `review.status` sur le champ `Status` du projet, vérifier si l’item est déjà dans cet état (idempotence), sinon exécuter `updateProjectV2ItemFieldValue` et vérifier la valeur retournée.
    - `report_blocked` : si `blocked.status` est défini, résoudre l’`optionId` et exécuter `updateProjectV2ItemFieldValue` (idempotent si déjà dans cette colonne) ; si `blocked.comment` est activé, publier le commentaire sur l’issue du dépôt d’issue comme aujourd’hui.
- **Rationale**: Aligne exactement les deux modes sur la clarification Q3 (une seule source de vérité par tracker), garde les mutations confinées à l’adaptateur GitHub (Symphony §11.5) et réutilise le client GraphQL + gestion de quota de `Publisher`.
- **Alternatives considered**:
  - Créer un trait générique `TrackerMutator` : rejeté (interdit par l’esprit de Symphony §11 et inutile pour un seul fournisseur).

### 7. Mapping du champ `Priority`

- **Decision**:
  - `tracker.provider.priority_field` (optionnel, chaîne non vide sur une ligne). Si absent, `Ticket.priority = None`.
  - `tracker.provider.priority_values` (optionnel, table `String -> i64` avec valeurs dans `1..=4`, clés normalisées par trim + lowercase).
  - Lorsqu’une valeur est lue sur le champ `priority_field` (champ `SingleSelect` ou `Text` ou `Number`), on applique d’abord `priority_values` s’il est défini, puis la table par défaut insensible à la casse :
    - `1` : `p0`, `urgent`, `1`
    - `2` : `p1`, `high`, `2`
    - `3` : `p2`, `medium`, `3`
    - `4` : `p3`, `low`, `4`
  - Toute autre valeur ou absence normalise à `None` (Symphony §11.3).
- **Rationale**: Couvre les 3 conventions majoritaires sans config tout en permettant n’importe quel libellé personnalisé (ex. en français `Critique`, `Haute`, `Moyenne`, `Basse`).
