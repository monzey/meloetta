# Plan d’implémentation — Fil d’activité en direct et détail Git des tickets

**Branche** : `meloetta/GH-40` | **Date** : 2026-12-10 | **Spécification** : [spec.md](spec.md)
**Entrée** : Spécification fonctionnelle GH-40

## Résumé

Enrichir le tableau de bord local et les adaptateurs d’agents pour afficher en direct :
1. Le titre des tickets (`issue_title`) et l’action normalisée en cours (`current_activity`) sur les cartes du tableau de bord (`/api/v1/state`, `/api/v1/events`, `/api/v1/{identifier}`).
2. Un tampon circulaire borné par ticket (50 étapes) et le dernier compte rendu de fin de tour (borné à 2 000 caractères), alimentés par les adaptateurs (`codex`, `antigravity`, `grok`), le canal de publication et les transitions clés du cycle de vie de l’orchestrateur.
3. Un aperçu Git en lecture seule calculé à la demande pour `GET /api/v1/{identifier}` (branche, SHA court/complet de `HEAD`, commits locaux en avance bornés, fichiers touchés en chemins relatifs bornés) dans un environnement Git isolé sans hooks ni verrous, renvoyant `null` proprement si la copie est absente, en préparation ou nettoyée.
4. Une vue détail interactive (tiroir/panneau navigable au clavier) dans le tableau de bord SolidJS, rafraîchie sur les événements SSE, ainsi que la mise à jour du contrat API et de `README.md`.

## Contexte technique

- **Langage / Version** : Rust édition 2024 (`cargo 1.99`) pour le service et ses adaptateurs ; JavaScript ES modules + SolidJS `1.9.12` + Vite `8.0.10` (`node 22`) pour le tableau de bord.
- **Dépendances structurantes** : Aucune nouvelle dépendance ajoutée (réutilisation de `axum`, `tokio`, `serde`, `serde_json`, `time`, `reqwest`, `solid-js`).
- **Stockage** : État en mémoire dans `Dashboard` (`BTreeMap<String, Issue>` avec `VecDeque<ActivityStep>` borné à 50 éléments par ticket) ; lecture Git en lecture seule à la demande sur le système de fichiers de la copie du ticket.
- **Tests** : `cargo test --locked` (unitaires et contrats Rust) + `npm --prefix dashboard test` (`node --test` avec SSR SolidJS via Vite) + `npm --prefix dashboard run build`.
- **Plateforme cible** : Linux (`127.0.0.1`, environnement devenv / Nix).
- **Contraintes de performance et de sûreté** :
  - Mémoire bornée par ticket (50 étapes, résumés d’étape <= 200 caractères, résumé de tour <= 2 000 caractères).
  - Aperçu Git borné (20 commits, 50 fichiers), délai court (3 s), `GIT_OPTIONAL_LOCKS=0`, `-c core.hooksPath=/dev/null`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, vérification du propriétaire `.git/meloetta-owner` et absence de liens symboliques.
  - Aucune fuite de secret, jeton, variable d’environnement, sortie brute de commande ou payload brut d’intégration dans les endpoints HTTP/SSE.

## Vérification constitutionnelle

| Principe | Statut | Justification |
| --- | --- | --- |
| I. Conformité à Symphony | Conforme | Étend `SPEC.md` §§ 13.7–13.7.2 en préservant tous les champs v1 existants, l’écoute loopback `127.0.0.1`, la 404 JSON et la séparation stricte entre observabilité et exécution. Les choix (bornes, format d’étapes, aperçu Git) sont documentés dans `data-model.md` et `contracts/dashboard.md`. |
| II. Implémentation en Rust | Conforme | Le modèle d’activité, l’extraction dans les adaptateurs, le tampon borné, l’aperçu Git et le serveur HTTP sont écrits en Rust et testés via Cargo. |
| III. Environnement géré par devenv | Conforme | Utilise uniquement les outils déjà présents dans `devenv.nix` (Rust, Node 22, Git, Bash) sans modification de dépendances. |
| IV. Indépendance des intégrations | Conforme | Le type interne `ActivityStep` et les événements `SessionEvent` sont agnostiques des agents ; chaque adaptateur (`codex.rs`, `antigravity.rs`, `grok.rs`) traduit son protocole natif en `ActivityStep` et résumé sanitizé. Aucun payload brut ne franchit la frontière de l’adaptateur. |
| V. Validation des comportements | Conforme | Tests automatisés prévus pour : extraction Codex / Antigravity / Grok, assainissement/masquage des secrets, bornage du tampon circulaire, aperçu Git (présent, détaché, tronqué, absent/nettoyé), API `/api/v1/state`, `/api/v1/events`, `/api/v1/{identifier}`, et rendu SolidJS (cartes + vue détail). |
| Contraintes techniques (dépendances) | Conforme | Aucune nouvelle dépendance Cargo ou npm. |

*Réévaluation post-conception* : Tous les principes restent satisfaits après définition du modèle de données et du contrat HTTP/SSE.

## Structure du projet

### Documentation (cette fonctionnalité)

```text
specs/018-dashboard-activity-git-detail/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── checklists/
│   └── requirements.md
├── contracts/
│   └── dashboard.md
└── tasks.md
```

### Code source impacté

```text
src/
├── agent.rs                           # ActivityKind, ActivityStatus, ActivityStep, assainissement, SessionEvent::Activity enrichi
├── workspace.rs                       # GitOverview, GitCommit, GitFileChange, Workspaces::git_overview (lecture seule isolée)
├── adapters/
│   ├── codex.rs                       # Extraction d’étapes et résumé de tour depuis app-server
│   ├── antigravity.rs                 # Extraction d’étapes et résumé de tour depuis stream-json
│   ├── grok.rs                        # Extraction d’étapes et résumé de tour depuis stream-json
│   └── github/publish/session.rs      # Étapes normalisées pour github_publish / github_handoff / github_review_feedback
├── orchestrator.rs                    # Propagation activité, résumé de tour, cycle de vie et référence workspace au Dashboard
└── dashboard.rs                       # issue_title, current_activity, tampon circulaire (50), last_turn_summary, aperçu Git sur GET /api/v1/{identifier}

dashboard/src/
├── live.js                            # fetchIssueDetail + helpers de rafraîchissement
├── App.jsx                            # Titre sur les cartes, action courante sur carte active, ouverture de la vue détail + rafraîchissement SSE
├── TicketDetail.jsx                   # Panneau détail du ticket (en-tête, PR/CI, état, résumé de tour, aperçu Git, timeline)
├── style.css                          # Styles du titre, action active, tiroir détail, aperçu Git et timeline
├── live.test.js                       # Tests connexion + chargement/rafraîchissement détail
├── metrics.test.js                    # Tests existants étendus avec issue_title / current_activity
└── detail.test.js                     # Tests SSR SolidJS des cartes enrichies et de TicketDetail (Git présent/absent, timeline, résumé)

tests/
├── codex_contract.rs                  # Tests d’extraction d’activité et résumé de tour Codex
├── antigravity_contract.rs            # Tests d’extraction d’activité et résumé de tour Antigravity
├── grok_contract.rs                   # Tests d’extraction d’activité et résumé de tour Grok
├── workspace.rs                       # Tests aperçu Git lecture seule (présent, détaché, borné, absent/nettoyé)
├── orchestration.rs                   # Tests fil d’activité bout-en-bout, cycle de vie et non-fuite de secrets
└── fixtures/
    ├── fake_app_server.sh             # Scénario d’activité Codex
    ├── fake_antigravity.sh            # Scénario d’activité Antigravity
    └── fake_grok.sh                   # Scénario d’activité Grok

README.md                              # Mise à jour de la section « Consulter le tableau de bord local »
```
