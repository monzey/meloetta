# Quickstart Validation Guide: Adaptateur tracker GitHub Projects

**Feature**: [spec.md](spec.md) · **Contract**: [contracts/github-project-adapter.md](contracts/github-project-adapter.md) · **Data Model**: [data-model.md](data-model.md)

## 1. Validation automatisée locale (sans accès réseau)

Dans l’environnement de développement `devenv` à la racine du dépôt :

```sh
cargo test --locked
```

Scénarios couverts par la suite automatisée :
1. **Rétrocompatibilité `kind: github`** : tous les tests existants de `workflow`, `github`, `publish`, `orchestrator` et `main` passent sans modification.
2. **Validation de configuration `github_project`** :
   - acceptation d’une configuration valide avec `owner`, `project_number`, `repository`, `token`, `active_states`, `terminal_states`, `required_labels: []`, `priority_field` et `priority_values` ;
   - rejet des configurations invalides (`active_states` / `terminal_states` vides ou qui se recouvrent, `review.label` ou `blocked.label` sur `github_project`, `review.status` dans `active_states` ou `terminal_states`, `blocked.status` dans `active_states`, `priority_values` hors `1..=4`).
3. **Adaptateur `GitHubProject` (serveur HTTP local mocké)** :
   - résolution `organization` / `user` (explicite et auto) ;
   - pagination multi-pages avec détection de boucle / curseur invalide ;
   - filtrage des brouillons, PRs, items archivés et issues d’autres dépôts ;
   - normalisation `Ticket` (`PVTI_...`, `GH-N`, `priority` par défaut et surchargée, `native_ref`, `blocked_by`, `dispatchable = false` si issue fermée ou bloquée) ;
   - `refresh` par `node(id: ...)` avec omission propre quand l’item est retiré ou archivé ;
   - gestion des quotas primaires et secondaires GraphQL.
4. **Publication, handoff et blocage** :
   - `github_handoff` marque la PR prête et déplace la carte vers `review.status`, avec rejeu idempotent ;
   - `report_blocked` déplace la carte vers `blocked.status` et publie le commentaire optionnel ;
   - `read_issue` vérifie `native_ref.issue_id` au lieu de comparer `ticket.id` (`PVTI_...`).
5. **Multi-workflows et reprise** :
   - coexistence d’un workflow `github` et d’un workflow `github_project` dans la même instance ;
   - deux workflows sur le même tableau GitHub Projects avec deux dépôts distincts traitant simultanément `GH-42` sans collision ;
   - plafonds `max_concurrent_agents_by_state` distincts sur deux colonnes actives ;
   - reprise après redémarrage depuis `.meloetta-recovery-*.json`.

## 2. Recette manuelle sur un tableau GitHub Projects v2

### Prérequis
- Un tableau GitHub Projects v2 (utilisateur ou organisation) muni d’un champ `Status` contenant par exemple `Todo`, `In Progress`, `In Review`, `Blocked`, `Done` et d’un champ optionnel `Priority`.
- Un jeton de lecture `MELOETTA_GITHUB_TOKEN` (`Projects: Read` + `Issues: Read`).
- Si publication/revue activée : un jeton dédié `MELOETTA_GITHUB_PUBLISH_TOKEN` (`Contents: Read and write`, `Pull requests: Read and write`, `Actions: Read`, `Projects: Read and write`, et `Issues: Read and write` si `blocked.comment: true`).

### Étapes
1. Créer un `WORKFLOW.md` suivant le contrat de [contracts/github-project-adapter.md](contracts/github-project-adapter.md#1-exemple-de-configuration-workflowmd).
2. Lancer Meloetta avec le tableau de bord local :
   ```sh
   cargo run --locked -- /chemin/vers/WORKFLOW.md --port 8080
   ```
3. Ajouter une issue ouverte du dépôt cible dans la colonne `Todo` :
   - Vérifier que Meloetta sélectionne `GH-<numéro>` au cycle suivant sans déplacer la carte au démarrage.
   - Vérifier qu’un brouillon ou une issue d’un autre dépôt ajouté dans `Todo` est ignoré.
4. Déplacer la carte hors des colonnes actives pendant un test ou laisser aboutir la PR + CI :
   - En cas de `github_handoff` réussi : la PR passe prête pour revue et la carte passe automatiquement en `In Review`.
   - Si la carte est ramenée en `Todo` après des commentaires de revue : Meloetta reprend le ticket dans sa copie existante.
   - Si la carte est déplacée en `Done` : Meloetta nettoie la copie de travail.
