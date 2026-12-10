# Spécification — Fil d’activité en direct et détail Git des tickets

**Branche** — `meloetta/GH-40` · **Date** — 2026-12-10 · **Statut** — Validée pour la planification

**Entrée** — GH-40 et [Symphony](../../SPEC.md) §§ 4.1.1, 4.1.6, 4.1.8, 9.2, 13.7, 13.7.1, 13.7.2, 15.1–15.3 et 17.5.

## Scénarios utilisateur et tests

### US1 — Voir en direct le titre et l’action en cours sur chaque carte (P1)

L’opérateur ouvre le tableau de bord local et identifie immédiatement chaque ticket grâce à son titre affiché aux côtés de son identifiant (dans les tentatives actives, les relances et les derniers résultats). Sur toute tentative active, l’opérateur voit en direct l’action normalisée en cours (commande exécutée, fichier lu ou modifié, appel d’outil, réflexion, message ou étape du cycle de vie), quel que soit l’agent exécutant la tentative.

**Pourquoi cette priorité** — C’est le besoin central d’observabilité : savoir sur quel ticket et quelle opération concrète Meloetta travaille à l’instant présent sans ouvrir les journaux.

**Test indépendant** — Simuler des événements d’activité normalisés provenant de Codex, Antigravity et Grok ainsi que des étapes de cycle de vie de l’orchestrateur, consulter l’instantané global et le flux d’événements en direct, puis vérifier le rendu des cartes du tableau de bord.

**Scénarios d’acceptation** :

1. **Étant donné** un ticket connu par l’orchestrateur (actif, en relance ou dans les derniers résultats), **quand** l’état global, le flux d’événements ou le détail du ticket est consulté, **alors** le titre du ticket est exposé et affiché à côté de son identifiant.
2. **Étant donné** une tentative active exécutée par Codex, Antigravity ou Grok qui exécute une commande, lit ou modifie un fichier, invoque un outil (y compris les outils de publication et de revue GitHub) ou émet un message, **quand** cet événement arrive, **alors** une étape normalisée courte est enregistrée et l’action courante s’actualise en direct sur la carte active.
3. **Étant donné** une longue session émettant un grand nombre d’étapes, **quand** le nombre d’étapes dépasse la capacité maximale par ticket, **alors** seules les étapes les plus récentes dans la fenêtre bornée sont conservées en mémoire, sans croissance illimitée.
4. **Étant donné** des événements contenant des jetons, variables d’environnement, sorties brutes de commande ou charges utiles brutes d’intégration, **quand** les projections publiques sont servies, **alors** aucune donnée sensible ou charge utile brute n’est exposée.

---

### US2 — Consulter la vue détail d’un ticket avec timeline et résumé de tour (P1)

L’opérateur sélectionne un ticket depuis le tableau de bord pour ouvrir une vue détail dédiée. Il y retrouve l’en-tête complet du ticket (identifiant, titre, lien GitHub, lien de PR, état CI et lien du run CI), l’état courant de la tentative ou de la relance planifiée, le dernier compte rendu de fin de tour lorsqu’il existe et la timeline chronologique des activités de l’agent et de l’orchestrateur, rafraîchie automatiquement en direct.

**Pourquoi cette priorité** — La vue détail permet de comprendre l’historique récent d’une tentative, le motif d’un échec ou d’une bascule d’agent et le compte rendu final produit par l’agent.

**Test indépendant** — Interroger la route de détail d’un ticket ayant une timeline d’étapes (agent + cycle de vie) et un résumé de fin de tour, vérifier la réponse et le rafraîchissement de la vue détail lorsqu’un événement SSE arrive, ainsi que le retour 404 JSON pour un ticket inconnu.

**Scénarios d’acceptation** :

1. **Étant donné** un ticket ayant enregistré des étapes d’agent et des étapes clés du cycle de vie (lancement, bascule d’agent, publication PR, observation CI, relance, échec ou remise), **quand** l’opérateur consulte son détail, **alors** la timeline bornée et le dernier résumé de fin de tour (tronqué à une taille sûre) sont présentés dans un ordre lisible.
2. **Étant donné** la vue détail ouverte sur un ticket, **quand** le flux en direct reçoit une nouvelle mise à jour d’état, **alors** la vue détail se rafraîchit automatiquement sans perdre la sélection courante et reste navigable au clavier (ouverture et fermeture).
3. **Étant donné** une demande de détail pour un identifiant absent de l’état mémoire, **quand** la route est interrogée, **alors** une réponse d’erreur structurée « introuvable » est renvoyée sans perturber le reste de l’interface.

---

### US3 — Inspecter l’aperçu Git en lecture seule de la copie de travail (P2)

Depuis la vue détail d’un ticket, l’opérateur inspecte l’état Git local de la copie de travail du ticket en lecture seule : branche courante, SHA court et complet de `HEAD`, commits locaux en avance sur la branche de base ou `origin/HEAD`, et résumé borné des fichiers ajoutés, modifiés ou supprimés (chemins relatifs uniquement). Lorsque la copie n’existe pas encore, est en préparation ou a été nettoyée, l’information est proprement indiquée comme indisponible sans provoquer d’erreur.

**Pourquoi cette priorité** — Permet de vérifier concrètement l’avancement du code (commits et fichiers touchés) avant même la publication d’une PR ou durant le débogage d’une relance.

**Test indépendant** — Préparer un dépôt Git local avec une branche, des commits en avance sur `origin/HEAD` et des fichiers modifiés/ajoutés/supprimés, interroger le détail du ticket et vérifier les données Git retournées ; répéter avec une copie absente ou nettoyée et vérifier l’absence d’erreur HTTP.

**Scénarios d’acceptation** :

1. **Étant donné** une copie de travail Git valide contenant des commits locaux en avance sur la référence de base et des changements dans l’arbre de travail, **quand** le détail du ticket est demandé, **alors** la réponse inclut en lecture seule la branche courante, le SHA court et complet de `HEAD`, la liste bornée des commits locaux (SHA court et sujet) et la liste bornée des fichiers touchés avec leurs chemins relatifs.
2. **Étant donné** une copie de travail inexistante, en cours de préparation, nettoyée ou invalide, **quand** le détail du ticket est demandé, **alors** la route répond avec succès et indique un aperçu Git absent (`null`), et l’interface affiche un état indisponible lisible.
3. **Étant donné** l’inspection Git déclenchée à la demande, **quand** les commandes Git s’exécutent, **alors** elles s’exécutent dans un environnement isolé sans hooks, sans modification du dépôt et sous un délai maximal court afin de ne pas bloquer le tableau de bord.

---

### US4 — Consulter un contrat d’API et une documentation à jour (P3)

L’opérateur et les consommateurs de l’API disposent d’un contrat documenté décrivant les nouveaux champs d’activité, de titre et d’aperçu Git, ainsi que d’un `README.md` présentant le fil d’activité en direct et la vue détail des tickets.

**Pourquoi cette priorité** — Garantit la maintenabilité du contrat d’observation locale et l’adoption par les opérateurs.

**Test indépendant** — Relire le contrat API et `README.md` face aux réponses réelles des endpoints et au rendu du tableau de bord.

**Scénarios d’acceptation** :

1. **Étant donné** la documentation du contrat d’API et `README.md`, **quand** un opérateur les consulte, **alors** les champs publics exposés (`issue_title`, activité courante, timeline d’activité, résumé de fin de tour et aperçu Git) et le comportement lorsque la copie est absente y sont décrits avec exactitude.

### Cas limites

- Si le titre du ticket change lors d’un rafraîchissement depuis le tracker, la projection met à jour `issue_title` immédiatement.
- Un ticket avec un très long résumé ou une commande très longue voit ses champs normalisés nettoyés (espaces normalisés, sans caractères de contrôle) et tronqués proprement aux frontières UTF-8 sans panique ni dépassement de taille.
- Une commande exécutée contenant des valeurs sensibles connues (par exemple des affectations `TOKEN=...`, `Authorization: Bearer ...`, ou la commande brute d’un secret) est expurgée ou réduite au nom de l’opération afin qu’aucun secret ni aucune sortie brute de commande ne fuite.
- Lorsque la copie est sur un `HEAD` détaché, l’aperçu Git expose `branch: null` tout en fournissant le SHA de `HEAD`, les commits et les fichiers modifiés.
- Lorsque la copie n’a aucun commit en avance ou aucun changement local, les listes retournées sont vides (et non en erreur).
- Lorsque le nombre de commits locaux ou de fichiers modifiés dépasse la borne configurée, les listes sont tronquées à la borne et le total ou l’indicateur de troncature permet de le signaler proprement.
- Une copie contenant des liens symboliques suspects ou un propriétaire inattendu n’est jamais inspectée par Git et renvoie proprement un aperçu Git absent (`null`).
- Un changement de portée (`tracker.scope`) lors du rechargement du workflow purge les données des tickets hors portée, y compris leur tampon d’activité et leur dernier résumé.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Les projections du tableau de bord (état global, flux SSE et détail d’un ticket) DOIVENT exposer le titre du ticket (`issue_title`) pour chaque ticket suivi (tentatives actives, relances et derniers résultats).
- **FR-002** — Le modèle interne d’événements de session DOIT porter une étape d’activité normalisée et agnostique de l’agent comprenant une catégorie (`command`, `file`, `tool`, `message`, `thinking` ou `lifecycle`), un résumé court borné en longueur, un statut optionnel (par exemple `running`, `completed`, `failed`) et un horodatage RFC 3339, ainsi qu’un résumé optionnel de fin de tour.
- **FR-003** — L’adaptateur Codex DOIT extraire des étapes d’activité normalisées à partir des notifications `app-server` (commandes exécutées, fichiers modifiés, appels d’outils y compris `github_publish`, `github_handoff` et `github_review_feedback`, réflexion éventuelle et message/compte rendu de fin de tour) sans exposer de charge utile brute ni de sortie de commande brute.
- **FR-004** — L’adaptateur Antigravity DOIT extraire des étapes d’activité normalisées à partir du flux `stream-json` (`step_update` / `tool_info` pour les commandes, lectures/éditions de fichiers, appels d’outils, erreurs, réflexion/message, ainsi que le résumé final issu de `result`), sans exposer de charge utile brute ni de sortie de commande brute.
- **FR-005** — L’adaptateur Grok DOIT également alimenter le même modèle normalisé d’étapes et de résumé de fin de tour à partir de son flux `stream-json` afin que tous les agents supportés par Meloetta présentent un fil d’activité cohérent.
- **FR-006** — L’orchestrateur et le tableau de bord DOIVENT conserver en mémoire, pour chaque ticket, un tampon circulaire borné d’étapes d’activité (50 dernières étapes au maximum) ainsi que le dernier résumé de fin de tour (borné en longueur), et enregistrer les étapes clés du cycle de vie (lancement de tentative, démarrage/fin de tour, bascule d’agent, publication PR, observation CI, planification/annulation de relance, échec, remise locale ou revue prête).
- **FR-007** — L’API publique DOIT exclure toute donnée brute d’intégration, variable d’environnement, jeton, identifiant secret ou sortie brute de commande dans tous ses endpoints (`/api/v1/state`, `/api/v1/events`, `/api/v1/{identifier}`).
- **FR-008** — La route de détail d’un ticket (`GET /api/v1/{issue_identifier}`) DOIT retourner l’état du ticket, sa timeline d’activité bornée, son dernier résumé de fin de tour (ou `null`), sa tentative active ou relance éventuelle, ainsi qu’un bloc d’aperçu Git en lecture seule (`git`) calculé à la demande.
- **FR-009** — L’aperçu Git en lecture seule DOIT vérifier que la copie existe et appartient au ticket, s’exécuter avec un délai court et un environnement Git isolé sans hooks, et fournir : la branche courante (ou `null` si `HEAD` détaché), le SHA court et complet de `HEAD`, une liste bornée des commits locaux en avance sur la branche de base / `origin/HEAD` (SHA court et sujet), et un résumé borné des fichiers modifiés/ajoutés/supprimés avec uniquement des chemins relatifs. Si la copie est absente, en cours de préparation, nettoyée ou inaccessible, `git` DOIT valoir `null` sans erreur HTTP.
- **FR-010** — L’interface du tableau de bord DOIT afficher `issue_title` aux côtés de `issue_identifier` sur toutes les cartes (tentatives actives, relances, derniers résultats) et afficher directement sur chaque carte active l’action normalisée en cours (libellé de catégorie + résumé court), mise à jour en direct via SSE.
- **FR-011** — L’interface du tableau de bord DOIT permettre d’ouvrir et fermer (y compris au clavier) une vue détail pour tout ticket affiché, alimentée par `GET /api/v1/{identifier}` et rafraîchie lors des mises à jour SSE, présentant : en-tête du ticket (identifiant, titre, lien GitHub, lien PR, état CI et lien du run CI), état courant de tentative ou de relance, dernier compte rendu de fin de tour, timeline d’activité en direct et aperçu Git de la copie (branche, commits locaux, fichiers touchés, ou message d’indisponibilité).
- **FR-012** — Le contrat d’API du tableau de bord et la documentation utilisateur (`README.md`) DOIVENT être mis à jour pour refléter ces ajouts sans casser la rétrocompatibilité des champs existants.

### Entités principales

- **Étape d’activité** — Entrée normalisée horodatée (RFC 3339) décrivant une action élémentaire de l’agent ou du cycle de vie de l’orchestrateur (`kind`, `summary`, `status` optionnel).
- **Fil d’activité du ticket** — Tampon circulaire borné des étapes les plus récentes (capacité fixe de 50) accompagné de l’action courante et du dernier résumé de fin de tour borné.
- **Aperçu Git de la copie** — Photographie lecture seule calculée à la demande d’une copie de travail locale : branche, `HEAD` (court et complet), commits locaux en avance bornés et résumé borné des fichiers touchés en chemins relatifs.
- **Détail de ticket** — Vue consolidée d’un ticket combinant ses métadonnées (`issue_identifier`, `issue_title`, liens, PR/CI), son état d’exécution ou de relance, son fil d’activité, son dernier résumé et son aperçu Git éventuel.

### Exigences Symphony

Cette fonctionnalité étend l’extension serveur HTTP optionnelle décrite dans [SPEC.md § 13.7, § 13.7.1 et § 13.7.2](../../SPEC.md#137-optional-http-server-extension) en préservant les champs existants (rétrocompatibilité v1), l’écoute en lecture seule sur `127.0.0.1`, la réponse 404 JSON pour un ticket inconnu et l’indépendance complète de l’orchestrateur vis-à-vis du tableau de bord. Elle respecte également [SPEC.md § 9.2 et § 15.1–15.3](../../SPEC.md#15-security-and-operational-safety) pour la sûreté des opérations sur les copies de travail et la non-divulgation des secrets.

## Critères de réussite

### Résultats mesurables

- **SC-001** — 100 % des cartes (tentatives actives, relances, derniers résultats) affichent le titre du ticket à côté de son identifiant, et 100 % des tentatives actives affichent en direct l’action normalisée en cours pour Codex, Antigravity et Grok.
- **SC-002** — Après l’émission de plus de 50 étapes d’activité pour un même ticket (par exemple 120 étapes), le tampon conservé en mémoire et retourné par le détail contient exactement les 50 dernières étapes, dans l’ordre attendu, sans fuite de mémoire.
- **SC-003** — L’interrogation du détail d’un ticket avec une copie Git valide retourne la branche, le SHA court et complet, les commits en avance bornés et les fichiers modifiés en chemins relatifs ; lorsque la copie est absente ou nettoyée, la même route répond avec un statut HTTP 200 et `git: null`.
- **SC-004** — Aucun test d’inspection des payloads API (`/api/v1/state`, `/api/v1/events`, `/api/v1/{identifier}`) ne révèle de secret, de jeton, de variable d’environnement, de chemin absolu hors copie dans l’aperçu Git ou de sortie brute de commande.
- **SC-005** — L’ensemble des suites automatisées (extraction Codex, Antigravity et Grok, bornage de timeline, aperçu Git présent/absent, routes HTTP/SSE du tableau de bord, composants SolidJS) et la compilation du paquet réussissent.

## Hypothèses

- La capacité par défaut du tampon circulaire par ticket est fixée à 50 étapes ; le résumé d’une étape est borné à 200 caractères et le résumé de fin de tour à 2 000 caractères.
- L’aperçu Git est borné à 20 commits locaux en avance et 50 fichiers modifiés, avec un délai d’exécution court (3 secondes par commande Git) pour garantir une réponse fluide de `GET /api/v1/{identifier}`.
- La branche de référence pour calculer les commits en avance utilise `origin/HEAD` lorsqu’elle est résoluble, avec repli sur `origin/<base>` ou la branche upstream configurée, et renvoie une liste vide si aucune référence amont n’existe.
- La route `GET /api/v1/state` (et donc les événements SSE `state`) expose `issue_title` et l’action courante (`current_activity`) afin de rester légère, tandis que la timeline complète bornée (50 étapes), le dernier résumé de tour (`last_turn_summary`) et l’aperçu Git (`git`) sont servis par `GET /api/v1/{identifier}`.
- Aucune nouvelle dépendance Rust ou JavaScript structurante n’est ajoutée ; les bibliothèques déjà présentes (`axum`, `tokio`, `serde`, `serde_json`, `time`, `solid-js`) suffisent.
