# Recherche et décisions techniques — GH-40

## Décision 1 : Portage des étapes dans `SessionEvent`

- **Décision** : Enrichir `SessionEvent::Activity` avec `step: Option<ActivityStep>` et `turn_summary: Option<String>` (accompagnés de constructeurs pratiques `SessionEvent::activity`, `SessionEvent::activity_step`, `SessionEvent::activity_summary`).
- **Justification** : Chaque trame reçue d’un adaptateur continue d’émettre un seul événement `SessionEvent::Activity`, ce qui préserve le comportement de battement de cœur (détection d’inactivité), évite la duplication des événements sur le canal et garantit que le résumé de fin de tour est capturé même lorsqu’une remise en revue (`ReviewReady` / `HandedOff`) court-circuite `TurnCompleted`.
- **Alternatives évaluées** :
  - Ajouter des variantes distinctes `SessionEvent::ActivityStep` et `SessionEvent::TurnSummary` : doublerait les événements émis pour chaque trame et complexifierait les contrats d’événements ordonnés des adaptateurs.
  - Porter le résumé dans `TurnCompleted` : manquerait le résumé lorsque l’adaptateur retourne tôt après `HandedOff` ou `ReviewReady`.

## Décision 2 : Projection légère sur `/api/v1/state` et détail enrichi sur `/api/v1/{identifier}`

- **Décision** : Exposer `issue_title` et `current_activity` sur chaque ticket dans `/api/v1/state` et dans le flux SSE `/api/v1/events`, tandis que `activity` (jusqu’à 50 étapes), `last_turn_summary` (jusqu’à 2 000 caractères) et `git` (calculé à la demande) sont servis uniquement par `GET /api/v1/{identifier}`.
- **Justification** : Garde les trames SSE compactes et rapides lors des rafraîchissements fréquents tout en affichant immédiatement le titre et l’action en cours sur les cartes. Évite d’exécuter des sous-processus Git à chaque tick SSE.
- **Alternatives évaluées** :
  - Inclure toute la timeline et l’aperçu Git dans `/api/v1/state` : augmenterait la taille des événements SSE et couplerait la latence du flux d’état à des appels Git disque.

## Décision 3 : Environnement Git en lecture seule sans verrous ni hooks

- **Décision** : Implémenter `Workspaces::git_overview` dans `src/workspace.rs` en réutilisant les garde-fous de propriété (`.git/meloetta-owner`, absence de liens symboliques et de nettoyage en cours) et en invoquant `git` avec `env_clear()`, `PATH` uniquement, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `--no-replace-objects`, `--git-dir=.git`, `--work-tree=.`, `-c core.hooksPath=/dev/null`, `-c core.fsmonitor=false`, sous un délai global de 3 secondes.
- **Justification** : Empêche l’exécution de hooks locaux non fiables, évite la création de `.git/index.lock` concurrent avec l’agent actif, interdit l’accès aux configurations globales et renvoie proprement `None` si la copie n’existe pas encore, est en cours de préparation ou a été nettoyée.
- **Alternatives évaluées** :
  - Ajouter la crate `git2` ou `gix` : introduirait une dépendance structurante lourde (contraire à la simplicité souhaitée et coûteuse dans le verrou Nix/Cargo) alors que `git` est déjà fourni par le paquet Nix et utilisé partout dans `workspace.rs` et `publish.rs`.

## Décision 4 : Assainissement et masquage des secrets dans les résumés

- **Décision** : Centraliser dans `src/agent.rs` les fonctions `sanitize_summary`, `sanitize_turn_summary` et `relative_path_summary` qui normalisent les blancs/caractères de contrôle, tronquent proprement aux frontières UTF-8 (200 caractères pour une étape, 2 000 caractères pour un résumé de tour), convertissent les chemins de fichiers en chemins relatifs à la copie (sans jamais exposer de chemin absolu hors copie) et masquent les motifs sensibles courants (assignations `*_TOKEN=`, `*_SECRET=`, `*_PASSWORD=`, `*_API_KEY=`, jetons `Bearer`, `ghp_`/`gho_`/`ghu_`/`ghs_`/`ghr_`/`github_pat_`/`sk-`/`xai-`, identifiants dans les URLs et appels internes `meloetta agent-tool` réduits au nom de l’outil).
- **Justification** : Garantit en profondeur qu’aucune donnée brute d’intégration, variable d’environnement, jeton, sortie brute de commande ou chemin de socket interne ne fuite dans l’API publique.
- **Alternatives évaluées** :
  - Laisser chaque adaptateur tronquer librement : risquerait des incohérences d’assainissement entre Codex, Antigravity et Grok.

## Décision 5 : Déduplication douce des étapes consécutives identiques

- **Décision** : Lorsqu’une nouvelle étape a exactement le même `(kind, summary, status)` que la dernière étape du tampon du ticket, mettre à jour uniquement son horodatage `at` au lieu d’empiler un doublon.
- **Justification** : Les flux comme `stream-json` d’Antigravity peuvent émettre plusieurs `step_update` successifs pour le même outil `ACTIVE` (par exemple lors des mises à jour de tokens) ; la déduplication consécutive préserve l’utilité des 50 emplacements du tampon circulaire tout en enregistrant chaque changement de statut (`running` → `completed` / `failed`) et chaque nouvelle action.
