# Tableau de bord local et API HTTP

Lance `meloetta --port 8080` et ouvre `http://127.0.0.1:8080`. Tu peux aussi
définir le port dans l’en-tête YAML de `WORKFLOW.md`.

```yaml
server:
  port: 8080
```

`--port` prime sur `server.port` et le port `0` laisse le système choisir un
port libre. L’événement JSON `dashboard_listening` donne l’adresse effective.
L’écoute est limitée à `127.0.0.1` et se configure au démarrage. Sans port
configuré, l’orchestrateur fonctionne sans serveur. Si l’ouverture du port
échoue, `dashboard_failed` signale l’erreur et l’orchestration continue.

La file Pulse Terminal réunit les tickets par priorité opérationnelle. Les
tentatives actives précèdent les relances, les échecs et les PR prêtes. Chaque
ticket apparaît une seule fois, même si sa dernière tentative a échoué.
**Toutes** rassemble ces quatre groupes. Les résultats les plus récents
apparaissent en premier dans chaque groupe.

À la reprise et à chaque cycle de poll, Meloetta retire un résultat récent
dès que le tracker confirme un état de `terminal_states` ou que GitHub
confirme la fermeture ou la fusion de la PR associée. Si une lecture échoue
et qu’aucune clôture n’est confirmée, la ligne reste visible jusqu’au prochain
contrôle. Le hub et **PR prêtes** tiennent compte de ces retraits. Les cumuls
de durée et de tokens par agent et modèle restent inchangés.

- Clique sur un indicateur pour filtrer la file, puis à nouveau pour revenir à
  **Toutes**. La recherche par identifiant, titre, agent ou raison et les
  filtres s’appliquent localement sans interrompre le flux SSE.
- Appuie sur **/** pour chercher, puis sur **Échap** pour quitter la saisie.
  **↑** et **↓** parcourent la file visible. Clique sur une ligne pour
  inspecter le ticket. Jusqu’à 900 px de large, **Fermer** ou **Échap**
  ramène à la file depuis l’inspecteur plein écran.
- Déplie **Système** dans **Agents & Tokens** pour consulter les cumuls de
  durée et de tokens, leur répartition par agent, les limites de débit,
  les suspensions pour quota et les copies de travail isolées.
- **Rafraîchir** agit immédiatement. Pour **Drainer** ou **Relancer**, clique
  une seconde fois avant que la barre de trois secondes ne disparaisse.
  **Échap** annule la confirmation en priorité. Le résultat apparaît sur place.

Chaque tentative active affiche sa durée en direct et son action courante
(`$` commande, `>` outil, sinon fichier, message, réflexion ou cycle).
L’inspecteur présente les compteurs disponibles et le dernier état CI observé
avec son horodatage et le lien du run GitHub Actions.

Le champ facultatif `last_attempt` conserve l’agent (`agent_kind`) et
la durée (`seconds_running`) de la dernière tentative terminée. Les historiques
antérieurs restent lisibles. Les tentatives actives indiquent aussi la limite
de tours configurée (`max_turns`).

Les boutons **Rafraîchir** et **Drainer** appellent, sur la même origine,
`POST /api/v1/refresh` et `POST /api/v1/drain`. Lorsque plusieurs workflows partagent le port, `/` sert le même
bundle et `GET /api/v1/workflows` décrit l’instance (rangs, préfixes
`/workflows/<rang>/`, compteurs, créneaux, tokens et activité assainie, sans
secret). Le hub affiche les deux activités en cours les plus récentes par
workflow (`GH-104 $ commande · GH-107 > outil`) ou, à défaut, la première
relance disponible. Les tuiles indiquent la prochaine relance, le nombre de CI
vertes parmi les PR prêtes et un identifiant d’échec définitif lorsque ces
données sont présentes. Le catalogue ajoute pour cela `next_retry_at`, `ci_ok`
et `failed_identifier` (nuls s’ils manquent).
Le drain de l’instance passe par `POST /workflows/1/api/v1/drain`. En
mode mono-workflow, `/api/v1/workflows` reste une route de ticket et répond
`404`.

Meloetta conserve les tokens cumulés, la durée des tentatives terminées par
agent et les 50 derniers résultats de tickets distincts, dont le dernier état
de revue et de CI observé. Redémarre avec la même racine, le même chemin de
workflow et le même dépôt pour les retrouver. La collecte se poursuit même
lorsque le serveur HTTP est désactivé.

Le fichier privé `.meloetta-observability-*.json` sous `workspace.root` est
remplacé atomiquement à chaque mise à jour des données enregistrées. Il contient
des métadonnées de ticket filtrées, avec les raisons libres et la timeline
d’activité réservées à la session en cours. Si le fichier est absent ou
inutilisable, `observability_read_failed` signale un démarrage avec un
historique vide. Une erreur d’écriture produit `observability_write_failed`.
Les relances et suspensions de quota utilisent leur fichier de reprise dédié.

La granularité dépend du flux natif de l’agent. Codex peut fournir le texte des
étapes de `Réflexion`. Pour cette catégorie, le
[mode headless d’Antigravity](https://antigravity.google/docs/cli/headless/)
(`agy --output-format stream-json`) fournit uniquement le compteur
`usage.thinking_tokens`, sauf lorsqu’une étape de réflexion explicite est
présente. Meloetta actualise le compte rendu pendant la réponse Antigravity et
ajoute le message assemblé à la clôture de l’étape.

Une commande, un outil ou un fichier qui passe d’en cours à terminé ou en échec
sans changer de libellé met à jour la dernière ligne (statut et heure) au lieu
d’en ajouter une seconde. Une réflexion encore en cours absorbe le texte qui la
prolonge. Un message identique au message précédent n’est pas empilé. Grok
regroupe les fragments de réflexion en une seule ligne, close à la fin du
raisonnement ; sans fragment, cette fin n’ajoute pas de ligne « Réflexion ».
Le compte rendu de tour Grok reprend le dernier message de l’assistant. Le
texte brut du résultat, qui peut coller les messages sans séparateur, ne sert
que s’il n’y a pas eu de message d’assistant. Claude marque ce message comme
terminé et la réflexion comme en cours, et n’ajoute pas un second message
lorsque le résultat reprend le dernier texte. Antigravity n’ajoute pas non plus
le message de résultat lorsqu’il vient d’être publié à la clôture de la réponse.

L’onglet **Activité & État** affiche les six étapes les plus récentes en premier. Si davantage
d’étapes sont disponibles, « Afficher tout » déplie l’historique conservé.

L’inspecteur se rafraîchit à chaque événement SSE via
`GET /api/v1/{issue_identifier}`. Les onglets **Activité & État** et **Git** présentent
l’en-tête du ticket (liens GitHub, PR et CI), l’état courant de la tentative ou
de la relance (incluant `session_id` et l’état tracker `state` sur les entrées
`running`), le dernier compte rendu de tour borné, la timeline
d’activité bornée aux 50 dernières étapes ainsi qu’un aperçu Git en lecture seule
de la copie de travail (branche courante, SHA de `HEAD`, commits locaux en avance
et fichiers modifiés en chemins relatifs ; `null` sans erreur lorsque la copie
est absente, en préparation ou nettoyée). `GET /api/v1/state` (et les événements
SSE `state`) expose également `rate_limits` (`null` tant qu’aucune limite de
débit n’a été observée, ou le dernier instantané JSON assaini) ainsi que
`session_id` et `state` sur chaque entrée `running`. Aucune donnée brute
d’intégration, variable d’environnement, jeton, en-tête d’authentification ou
sortie brute de commande n’est exposée. Le suivi continue entre les tentatives
et les données restent en mémoire jusqu’au redémarrage.
[Contrat du tableau de bord](../specs/018-dashboard-activity-git-detail/contracts/dashboard.md) ·
[Contrat API HTTP §13.7.2](../specs/GH-81-http-api-refresh-rate-limits/contracts/http-api.md) ·
[Suivi de la CI](../specs/015-follow-pull-request-ci/contracts/ci-follow-up.md)

## Déclencher immédiatement un rafraîchissement (`POST /api/v1/refresh`)

Pour forcer immédiatement un cycle de réconciliation et de sondage du tracker
sans attendre la fin du `polling.interval_ms`, appelle localement l’endpoint
same-origin `POST /api/v1/refresh` (lié exclusivement à `127.0.0.1`, corps vide
ou `{}`) :

```sh
curl -i -X POST http://127.0.0.1:8080/api/v1/refresh
```

- **Accepté (`202 Accepted`)** : met en file un cycle immédiat `reconcile` +
  `poll` (avec rechargement préalable de `WORKFLOW.md`) et renvoie
  `{"queued": true, "coalesced": false, "requested_at": "...", "operations": ["poll", "reconcile"]}`.
  Les demandes concurrentes ou reçues pendant qu’un rafraîchissement est déjà en
  attente ou en cours sont fusionnées (`"coalesced": true`).
- **Origine croisée ou hôte non local (`403 Forbidden`)** : même garde
  same-origin que `POST /api/v1/{issue_identifier}/retry`.
- **Corps JSON invalide ou champs inconnus (`400 Bad Request`)**, **méthode non
  autorisée ex. `GET` (`405 Method Not Allowed`)** et **orchestrateur
  indisponible (`503 Service Unavailable`)** : renvoient une enveloppe JSON
  `{"error":{"code":"...","message":"..."}}`.
  [Contrat API HTTP §13.7.2](../specs/GH-81-http-api-refresh-rate-limits/contracts/http-api.md)

## Relancer un ticket bloqué sans redémarrer Meloetta

Lorsqu’un ticket est dans un état relançable (**échec définitif**, **relance
planifiée** ou **remise locale**), l’inspecteur affiche un bouton
**Relancer** qui permet de le réarmer sans redémarrer Meloetta, sans
interrompre les autres tentatives actives et sans perdre les métriques ni
l’historique en mémoire.

La même opération est disponible localement via l’endpoint same-origin
`POST /api/v1/{issue_identifier}/retry` (lié exclusivement à `127.0.0.1`) :

```sh
curl -i -X POST http://127.0.0.1:8080/api/v1/GH-69/retry
```

- **Échec définitif, relance planifiée ou remise locale (`202 Accepted`)** :
  lève le blocage en mémoire (ou avance l’échéance de relance à maintenant),
  retire de façon sûre un éventuel marqueur `.git/meloetta-local-handoff` (sauf
  si le corps JSON précise `{"clear_local_handoff": false}`), journalise
  `event = "operator_retry_requested"` et déclenche une vérification immédiate
  au cycle suivant.
- **Tentative déjà active ou ticket non relançable (`409 Conflict`)** : refuse
  l’opération sans interrompre la tentative en cours.
- **Ticket inconnu (`404 Not Found`)** : renvoie une erreur JSON cohérente.
- **Origine croisée ou hôte non local (`403 Forbidden`)** : bloque toute requête
  cross-origin.

La relance passe par la réconciliation normale de l’orchestrateur et respecte
intégralement les labels requis, l’état actif/terminal GitHub, les dépendances
`blocked_by`, les suspensions de quota d’agents, `max_concurrent_agents` (ainsi
que `max_concurrent_agents_by_state`) et le rechargement à chaud de
`WORKFLOW.md`. [Contrat de relance opérateur](../specs/GH-69-dashboard-ticket-retry/contracts/retry-api.md)

Vite compile l’interface Solid avant son intégration aux paquets Nix et aux
binaires publiés. Depuis les sources, construis-la dans devenv avant de lancer Cargo.

```sh
npm --prefix dashboard ci
npm --prefix dashboard run build
cargo run --locked -- --port 0
```

## Dépannage des statuts courants

- **`antigravity_permission_denied`** (« Action refusée par Antigravity ») :
  une action n’a pas obtenu l’approbation requise en mode headless (y compris
  lorsque `agy` signale le refus sur `stderr` et termine avec un code de sortie
  `0`). Vérifie le diagnostic `stderr`, les règles explicites dans
  `~/.gemini/antigravity-cli/settings.json` (ou via `/permissions`), le mode
  effectif (`antigravity.mode`, `agentMode`, disponibilité du sandbox Linux) et
  `toolPermission` (voir
  [Permissions headless Antigravity](cli-agents.md#permissions-headless-antigravity)). Retire
  le label configuré sous `github_publish.blocked.label` sur l’issue GitHub s’il
  est posé, puis relance depuis l’inspecteur ou via
  `POST /api/v1/{issue_identifier}/retry`.
- **`agent_quota_wait`** (« En attente de la disponibilité d’un agent ») : tous
  les agents configurés dans `agent.kind` et `agent.fallback` sont en cooldown
  après un épuisement de quota. Vérifie `agent.fallback` dans `WORKFLOW.md` et
  consulte les journaux JSON `agent_suspended` (`agent_kind`, `due_at`,
  `reset_announced`) pour connaître l’échéance de reprise.
- **`issue_refresh_failed`** (« Lecture du ticket impossible ») : échec de
  l’appel API GitHub lors du rafraîchissement du ticket (erreur réseau, jeton
  `MELOETTA_GITHUB_TOKEN` invalide ou insuffisant, ou *rate limit* GitHub).
  Vérifie le champ `reason` dans les journaux JSON `refresh_failed`, puis
  contrôle la connectivité, le jeton ou l’échéance du quota GitHub (un cycle
  immédiat peut être déclenché via `POST /api/v1/refresh`).
- **`max_failures_reached`** (« Plafond d’échecs consécutifs atteint ») : le
  ticket a atteint la limite configurée sous `agent.max_consecutive_failures` et
  cesse d’être relancé automatiquement. Corrige la cause des échecs (inspecteur, journaux, lien CI ou commentaire de blocage), retire le label de
  blocage `github_publish.blocked.label` s’il est posé, puis relance depuis
  l’inspecteur ou via `POST /api/v1/{issue_identifier}/retry` (ce qui
  remet le compteur d’échecs consécutifs à zéro sans redémarrer le service).
