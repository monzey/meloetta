# Recherche — Signaler les blocages définitifs sur le ticket GitHub (GH-70)

## 1. Politique sur le label de routage et prévention des boucles

- **Décision** : Conserver le(s) label(s) de routage (`tracker.required_labels`) sur l’issue lors de l’ajout de `github_publish.blocked.label`, et exclure de l’éligibilité tout ticket portant déjà ce label de blocage (en complément de l’ensemble `blocked` en mémoire). Rejeter en validation un `blocked.label` identique (insensible à la casse) à un label de `tracker.required_labels`.
- **Justification** :
  - L’issue reste visible dans GitHub et dans les vues `gh-dash` filtrées sur le label de routage (ex. `label:meloetta`), tout en affichant immédiatement le badge `meloetta-blocked`.
  - On évite de supprimer des labels potentiellement partagés avec d’autres workflows de triage (d’autant que `github_publish.review` peut ne pas être configuré).
  - L’exclusion dans `Workflow::eligible` (ainsi que dans `reconcile_retry` et `scan_ready_reviews`) garantit qu’un redémarrage de Meloetta ne relance pas le ticket en boucle tant que l’opérateur n’a pas retiré le label de blocage.
  - L’ensemble `blocked` en mémoire reste la garantie de secours si `blocked.label` n’est pas configuré ou si l’appel API GitHub échoue.
- **Alternatives écartées** :
  - *Retirer le label de routage* : ferait disparaître l’issue des filtres `label:meloetta` dans `gh-dash`, deviendrait ambigu en présence de plusieurs `required_labels`, et nécessiterait une écriture destructive supplémentaire.
  - *Conserver le label de routage sans filtre d’éligibilité* : provoquerait une boucle de relance à chaque redémarrage du service.

## 2. Interface interne (principe IV de la constitution)

- **Décision** : Étendre le trait `Agent` (`src/agent.rs`) avec un type interne `BlockedReport` (agent optionnel, motif, extrait sanitisé optionnel) et une méthode asynchrone `report_blocked(&self, ticket: &Ticket, report: &BlockedReport) -> Result<(), String>` dotée d’une implémentation par défaut no-op. `WorkflowAgents` (`src/main.rs`) délègue à `Publisher::report_blocked` dans `src/adapters/github/publish/blocked.rs`.
- **Justification** :
  - Suit exactement le patron existant dans Meloetta (`ready_reviews`, `check_ready_review`, `reactivate_review`, `follow_review`, `sync_review_base`), qui maintient tous les appels et types GitHub confinés dans `src/adapters/github/`.
  - Permet de tester l’orchestrateur dans `tests/orchestration.rs` avec `FakeAgent` (double local sans socket) et l’adaptateur dans `src/adapters/github/publish/tests.rs` (via `FakeGitHub`) puis en contrat HTTP réel dans `tests/github_contract.rs`.
- **Alternatives écartées** :
  - *Ajouter une méthode d’écriture sur `Tracker`* : mélangerait les opérations de lecture (`MELOETTA_GITHUB_TOKEN`) et les opérations d’écriture authentifiées par le jeton dédié (`MELOETTA_GITHUB_PUBLISH_TOKEN`), en contradiction avec la séparation des jetons de Meloetta.

## 3. Source de l’extrait borné et sanitisation

- **Décision** : Mémoriser dans `Running<T>` le dernier extrait sanitisé observé (`last_excerpt: Option<String>`), alimenté par `SessionEvent::Activity` (`turn_summary` en priorité, ou `step.summary` lorsque `step.status == Some(ActivityStatus::Failed)`), indépendamment de l’activation du tableau de bord. Re-sanitiser et borner cet extrait via `sanitize_blocked_excerpt` (`MAX_BLOCKED_EXCERPT_CHARS = 500`, réutilisant `sanitize_turn_summary` + neutralisation de `<!--` en `&lt;!--`).
- **Justification** :
  - Tous les adaptateurs d’agent (`Codex`, `Antigravity`, `Grok`) émettent déjà des événements `SessionEvent::Activity` avec des résumés et étapes d’échec sanitisés.
  - La double sanitisation dans `src/agent.rs` garantit qu’aucun secret (jetons, clés API, `Authorization`, identifiants URL) ni marqueur HTML parasite ne peut fuiter vers GitHub, même si un double de test fournit un texte brut.
- **Alternatives écartées** :
  - *Lire l’extrait depuis le tableau de bord* : le tableau de bord est optionnel (`--port`) et peut être désactivé.
  - *Transmettre stderr ou le flux brut de l’agent* : contrevient explicitement à la contrainte « sans fuite de secrets ni de sortie brute d’agent ».

## 4. Déduplication des commentaires

- **Décision** : Insérer en tête du commentaire un marqueur HTML déterministe `<!-- meloetta:blocked reason=<code_motif> -->`. Avant de publier, paginer `GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100&page=<n>` et annuler la publication si un commentaire existant contient déjà ce marqueur.
- **Justification** :
  - Cohérent avec le marqueur `<!-- meloetta:review -->` déjà utilisé pour les PR.
  - Idempotent même après redémarrage (aucun état local supplémentaire à persister).
  - Évite le spam si le même motif se reproduit (même avec un extrait légèrement différent) tout en publiant un nouveau commentaire si un motif distinct survient.
- **Alternatives écartées** :
  - *Déduplication uniquement en mémoire* : ne survit pas au redémarrage.
  - *Hash incluant l’extrait complet* : provoquerait des commentaires dupliqués dès qu’un horodatage ou détail mineur change dans l’extrait pour le même motif.

## 5. Rechargement à chaud et compatibilité de la reprise sur disque

- **Décision** : Ajouter `#[serde(default, skip_serializing_if = "Option::is_none")]` sur `GitHubPublishSettings::blocked` et comparer uniquement `base` et `review` (`same_review_target`) pour décider si le suivi de revue/CI doit être invalidé lors d’un rechargement ou d’une restauration.
- **Justification** :
  - Préserve la compatibilité descendante avec les fichiers `.meloetta-recovery-*.json` existants.
  - Permet d’activer ou modifier `github_publish.blocked` à chaud sans annuler un suivi `ci_waiting` en cours.
