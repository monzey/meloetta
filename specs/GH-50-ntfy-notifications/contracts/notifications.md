# Contrat — Notifications opérateur et adaptateur `ntfy`

## 1. Schéma YAML (`WORKFLOW.md`)

`notifications` est une extension top-level optionnelle (`SPEC.md` §5.3), distincte de `hooks` (§5.3.4).

```yaml
notifications:
  ntfy:
    url: $MELOETTA_NTFY_URL          # requis si ntfy activé ($VAR recommandé)
    token: $MELOETTA_NTFY_TOKEN      # optionnel (Authorization: Bearer <token>)
    events: [pr_published, review_ready]  # défaut ; aussi ci_failed, attempt_failed, quota_wait
    timeout_ms: 10000                # défaut 10000, entier strictement positif
```

### Règles de validation et valeurs par défaut

| Champ | Type | Défaut | Validation |
| --- | --- | --- | --- |
| `notifications` | objet ou `null` | absent (désactivé) | Clés inconnues rejetées (`deny_unknown_fields`). Sans `ntfy`, aucune notification ni prérequis. |
| `notifications.ntfy` | objet ou `null` | absent (désactivé) | Clés inconnues rejetées (`deny_unknown_fields`). |
| `notifications.ntfy.url` | chaîne | requis si `ntfy` présent | Non vide, sans caractères de contrôle. Référence `$VAR_NAME` (`[A-Za-z_][A-Za-z0-9_]*`) résolue dans l’environnement (absente/vide = erreur) ou URL littérale `http://`/`https://` valide avec hôte et chemin de topic non vide. |
| `notifications.ntfy.token` | chaîne ou `null` | `null` | Si chaîne, non vide et sans caractères de contrôle. Référence `$VAR_NAME` résolue dans l’environnement (absente/vide = traitée comme manquante, pas d’en-tête `Authorization`) ou valeur littérale sur une ligne. |
| `notifications.ntfy.events` | liste de chaînes | `[pr_published, review_ready]` | Valeurs autorisées : `pr_published`, `review_ready`, `ci_failed`, `attempt_failed`, `quota_wait`. Valeur inconnue rejetée. Doublons dédupliqués. |
| `notifications.ntfy.timeout_ms` | entier positif | `10000` | Strictement positif (`>= 1`). |

### Rechargement dynamique (`SPEC.md` §6.2)

- Les modifications valides de `notifications` dans `WORKFLOW.md` (activation, désactivation, changement d’URL, de jeton, d’événements ou de délai) s’appliquent à chaud aux notifications suivantes sans redémarrage.
- Une configuration invalide lors d’un rechargement est rejetée (`event = "workflow_reload_failed"`) tout en conservant la dernière configuration valide active.

## 2. Contrat HTTP de l’adaptateur `ntfy` (`src/adapters/ntfy.rs`)

- **Méthode et cible** : `POST <url du topic configurée>`, redirections HTTP désactivées (`Policy::none()`), délai maximal `timeout_ms`.
- **En-têtes** :
  - `Title` (UTF-8 sur une ligne, sans caractères de contrôle) :
    - `pr_published` : `<IDENTIFIANT> — PR publiée`
    - `review_ready` : `<IDENTIFIANT> — PR prête pour revue`
    - `ci_failed` : `<IDENTIFIANT> — CI en échec`
    - `attempt_failed` : `<IDENTIFIANT> — Échec définitif`
    - `quota_wait` : `Meloetta — Quotas épuisés`
  - `Click` (optionnel, URL HTTP(S) sur une ligne) :
    - `pr_published`, `review_ready` : `pull_url` (sinon `issue_url`)
    - `ci_failed` : `run_url` (sinon `pull_url`, sinon `issue_url`)
    - `attempt_failed` : `issue_url` (sinon `pull_url`)
    - `quota_wait` : omis
  - `Authorization` : `Bearer <token>` uniquement si `token` est résolu et non vide.
- **Corps texte (`text/plain; charset=utf-8`)** :
  - Concis, borné, assaini (aucun secret, aucune sortie brute d’agent, aucun diff).
  - Événements liés à un ticket : titre du ticket + ligne synthétique selon l’événement (SHA abrégé sur 7 caractères pour `pr_published`/`review_ready`/`ci_failed`, motif concis pour `attempt_failed`).
  - `quota_wait` : indication de suspension de tous les agents configurés + prochaine échéance annoncée (`due_at`).
- **Codes de réponse** :
  - `2xx` : succès.
  - Tout autre statut HTTP : échec renvoyant uniquement `ntfy HTTP status <code>` (corps de réponse ignoré).

## 3. Politique de file bornée, saturation et diagnostics (`SPEC.md` §13.2, §13.7, §15.3)

- **Asynchrone et non bloquant** : l’orchestrateur ne fait jamais `.await` sur l’envoi HTTP.
- **Capacité bornée** : au plus `32` notifications en attente ou en vol simultanément (file FIFO).
- **Politique de saturation** : lorsque la capacité est atteinte, toute notification supplémentaire est immédiatement abandonnée sans attendre de place, avec l’avertissement structuré :
  - `event = "notification_dropped"`
  - `kind` (nom de l’événement)
  - `reason = "notification_queue_full"`
  - `issue_id`, `issue_identifier` (présents uniquement pour les événements liés à un ticket)
- **Journalisation des échecs** : toute erreur réseau, statut HTTP non-2xx ou dépassement de délai produit un avertissement structuré :
  - `event = "notification_failed"`
  - `kind`
  - `reason` (motif expurgé excluant le jeton, les identifiants intégrés d’URL et l’URL complète du topic, y compris quand `reqwest` inclut l’URL dans son erreur)
  - `issue_id`, `issue_identifier` (présents uniquement pour les événements liés à un ticket)
- **Confidentialité des sous-processus** :
  - Toutes les variables d’environnement référencées par `$VAR_NAME` dans `notifications` sont retirées de l’environnement transmis aux hooks workspace (`Workspaces::with_removed_env`) et à tous les sous-processus d’agents (`codex`, `antigravity`, `grok`, `claude`).
  - Les valeurs résolues (`url`, `token`) sont ajoutées au rédacteur de secrets (`SecretRedactor`) afin d’être expurgées des diagnostics.
