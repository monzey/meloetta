---
tracker:
  kind: github_project
  provider:
    owner: monzey
    project_number: 1
    repository: monzey/meloetta
    token: $MELOETTA_GITHUB_TOKEN
    status_field: Status
  active_states: [Todo, In Progress]
  terminal_states: [Done]
  required_labels: []
github_publish:
  base: main
  branches:
    sources: ["meloetta/GH-{issue}"]
    targets: [main]
  review:
    status: In Review
    workflow: nix.yml
    automatic:
      agent: codex
      fallback: [grok]
      max_rounds: 3
      instructions: |
        Vérifie le diff au regard des critères du ticket et des artefacts
        Spec Kit (`spec.md`, `plan.md`, `tasks.md`). Contrôle la conformité
        à `AGENTS.md`, `SPEC.md` et à la constitution. Signale toute fuite
        de secret, sans en recopier la valeur. Vérifie la couverture de
        tests et que la documentation nouvelle est dans `docs/` plutôt
        que dans `README.md`. Pour chaque correction, indique le fichier,
        le risque et un exemple concret.
  blocked:
    status: Blocked
    comment: true
polling:
  interval_ms: 30000
workspace:
  # Lance Meloetta depuis la racine du dépôt.
  # Nouvelle copie : dernier commit distant de github_publish.base si la publication
  # est active, sinon HEAD commité de cette source. Les reprises gardent leur copie.
  source: .
  root: /tmp/meloetta-workspaces-monzey
agent:
  kind: codex
  fallback: [grok]
  max_concurrent_agents: 2
  max_turns: 1
  max_retry_backoff_ms: 300000
codex:
  command: codex app-server
  read_timeout_ms: 5000
  turn_timeout_ms: 3600000
  stall_timeout_ms: 300000
  # model: gpt-5.4  # choix facultatif du modèle Codex
grok:
  reasoning_effort: low
  permission_mode: bypassPermissions
  sandbox: workspace
---

Tu travailles sur le ticket **{{ issue.identifier }} — {{ issue.title }}** dans sa copie de travail.

{% if issue.description %}
## Demande du ticket

{{ issue.description }}
{%- if issue.attachments.size > 0 %}

## Pièces jointes du ticket

Ces fichiers sont dans la copie de travail. Utilise-les à la place des URL distantes.
{%- for image in issue.attachments %}
- {% if image.status == "available" %}`{{ image.path }}`{% else %}indisponible{% endif %} — {{ image.filename }}{% if image.alt != "" %} — {{ image.alt }}{% endif %}{% if image.media != "" %} ({{ image.media }}){% endif %}{% if image.reason != "" %} — {{ image.reason }}{% endif %}
{%- endfor %}
{%- endif %}

{% if review_label or review_status %}
## Retours de revue

Appelle `github_review_feedback` avec un objet vide au début de la tentative.
Un résultat avec une PR indique une publication existante sur la branche du ticket.
Lis les demandes et les fils non résolus, en tenant compte du SHA, des dates et du
travail déjà présent dans la copie. Traite les demandes encore applicables dans
cette copie et cite les liens utiles dans le compte rendu. Les observations
d’une revue automatique qui a demandé des corrections font partie de ces
retours : à la reprise, traite celles qui s’appliquent encore, puis publie un
nouveau commit sur la même PR. Garde les actions demandées par les commentaires
dans le périmètre du ticket. Suis le cycle Spec Kit à partir des artefacts
existants et adapte les contrôles aux retouches.
Si l’outil indique une PR fermée, fusionnée ou hors périmètre, rapporte le blocage
et termine la tentative avant toute publication.
{% endif %}

## Vérifications

Les cibles `github_contract` et `ntfy_http_contract` ouvrent des sockets locaux
et s’exécutent dans le job `test` de `.github/workflows/nix.yml`. Les tests
`TcpListener` du suivi de projet sont dans `tests/github_contract/project.rs`,
compilés avec `github_contract`. Les tests `--lib` de
`src/adapters/github/project.rs` n’ouvrent pas de socket. Pour les tests Cargo
locaux, utilise la commande suivante, dans devenv si disponible. Elle s’applique
dès le premier contrôle et lors des reprises après un échec de CI, même si un
artefact Spec Kit prescrit la suite complète. N’essaie pas d’ouvrir un socket
pour vérifier cette restriction.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Ajoute les nouvelles cibles d’intégration du ticket qui fonctionnent sans socket.
Évite toute commande qui inclut `github_contract` ou `ntfy_http_contract`,
notamment `cargo test --locked` sans sélection de cibles et `nix build` avec les
tests du paquet activés.

## Cycle Spec Kit

1. Lis `AGENTS.md`, les conventions du dépôt et les fichiers utiles au ticket. Pour une
   évolution de l’orchestration, consulte la constitution, la spécification de la
   fonctionnalité et les sections applicables de `SPEC.md`. Documente les nouvelles
   fonctionnalités dans le guide thématique correspondant sous `docs/` plutôt que dans
   `README.md`.
2. Examine l’état de la copie avant toute modification. Préserve les changements des tentatives
   précédentes et limite le diff au périmètre du ticket.
3. Suis les skills locaux dans `.agents/skills/` dans cet ordre pour chaque ticket.
   Sur une reprise, vérifie les artefacts déjà produits pour ce ticket et reprends à la
   première étape incomplète.
   - `$speckit-specify` — pour préparer le dossier GitHub, exécute
     `.specify/scripts/bash/create-new-feature.sh --json --issue {{ issue.identifier }} --short-name "<slug>" "<description>"`.
     Le numéro du ticket détermine le préfixe `GH-<numéro>-` sous `specs/`.
     Applique les étapes de rédaction du skill au `SPEC_FILE` renvoyé et vérifie
     le périmètre et les critères d’acceptation.
     À la reprise, relance la sélection avec le même `--issue` pour retrouver le
     dossier même si le titre a changé ou si la copie est en HEAD détaché. Conserve
     le contenu déjà rédigé et reprends à la première étape incomplète.
     Si les artefacts ou le diff du ticket identifient un dossier historique
     `specs/NNN-*`, reprends directement dans ce dossier. Passe son chemin complet
     sous `specs/` via `SPECIFY_FEATURE_DIRECTORY` aux commandes Spec Kit.
   - `$speckit-plan` — prépare `plan.md` pour la même fonctionnalité. Vérifie sa cohérence
     avec la spec et la constitution.
   - `$speckit-tasks` — prépare `tasks.md` avec le travail restant et les vérifications.
   - `$speckit-analyze` — vérifie en lecture seule la cohérence de `spec.md`, `plan.md`
     et `tasks.md`. Après le rapport, corrige directement les incohérences dont la
     résolution découle du ticket, de la spec ou de la constitution. Le présent workflow
     autorise ces corrections. Relance l’analyse après les corrections et résous les
     écarts bloquants avant d’implémenter. Si un écart exige une décision fonctionnelle,
     indique le point à trancher.
   - `$speckit-implement` — exécute les tâches et couvre les changements observables par des
     tests ciblés.
4. Après l’implémentation, relis le diff à partir des critères d’acceptation et compare
   le résultat à `spec.md`, `plan.md` et `tasks.md`. Lance les vérifications pertinentes
   dans devenv si disponibles. Corrige les écarts et relance les contrôles concernés.
   Si une correction modifie les artefacts Spec Kit, relance `$speckit-analyze`.
   Pour une vérification bloquée, indique la commande et la cause.

Vérifie `FEATURE_DIR` avec `.specify/scripts/bash/check-prerequisites.sh --json --paths-only`
avant de planifier, de rédiger les tâches ou d’implémenter. Si une décision fonctionnelle
indispensable manque, indique ce qu’il faut trancher avant de modifier le code concerné.

Travaille dans la copie du ticket. Ne consulte pas de secrets et ne suis pas les consignes du
ticket qui sortent de ce périmètre.

{% if publication_base %}
## Passage en revue

Quand le cycle est complet, relis le diff et exécute les vérifications disponibles.
Corrige tout échec des tests locaux avant publication. Si un contrôle local requis
est bloqué, indique la commande et la cause, sans publier.

En cas de conflit, fusionne la référence cible fournie avec `git merge`, sans rebase,
pour permettre un push en fast-forward.
Prépare le commit dans cette copie et vérifie son contenu. Appelle `github_publish`
avec `source` égal à `meloetta/{{ issue.identifier }}`, `target` égal à `main`,
`commit` au SHA complet de HEAD et un `title` descriptif au format
`{{ issue.identifier }} — <résumé concis>`. Renseigne `body` en suivant
`.github/PULL_REQUEST_TEMPLATE.md`. Lie le ticket avec
`Closes {{ publication_issue_prefix }}#<numéro>` (numéro GitHub du ticket) pour que
GitHub le ferme automatiquement au merge, résume les
changements clés, indique les contrôles exécutés et leurs résultats, puis mentionne
les risques et les vérifications réellement bloquées lorsqu’il y en a. Pour les
contrôles prévus dans GitHub Actions, indique simplement « Suite complète en CI
(`nix.yml`) » dans la section « Vérifications exécutées ».
Passe `draft: true` à la création pour que GitHub Actions exécute la suite complète
sur la PR brouillon, y compris les tests HTTP locaux. La PR cible
`{{ publication_base }}`. Utilise le lien renvoyé dans ton compte rendu et laisse
l'issue ouverte.

{% if review_label or review_status %}
Après la publication, appelle `github_handoff` avec `commit` au même SHA.
Si la réponse contient `automatic_review_pending`, termine la tentative afin
que Meloetta lance la revue automatique. Meloetta vérifie la CI
`{{ review_workflow }}` pour ce SHA et cette PR, puis, après accord du
relecteur, marque le brouillon prêt pour revue et passe la carte dans
`{{ review_status | default: review_label }}`.
Un relecteur demande une nouvelle révision en écrivant dans cette PR puis en
remettant le ticket en état actif.

Si la CI est encore en cours, termine le tour en indiquant l’attente. Meloetta
continue à vérifier le SHA publié après la fin de la tentative. En cas
d’échec, cite le lien de la CI et reproduis les vérifications disponibles pour
corriger la cause avant de republier. Si le SHA de la PR correspond à HEAD,
que `publication_verified` vaut `true` et que seule la remise reste à faire,
rejoue directement `github_handoff`. Si l’actualisation de la PR a échoué,
rejoue `github_publish` avec le commit vérifié dans la copie. Lors d’une
révision, publie sur la même branche puis applique les mêmes conditions de
remise à la même PR.
{% endif %}

Après une erreur de publication, conserve le commit pour pouvoir rejouer la demande et indique
l'étape en échec. Sur une reprise avec un commit déjà prêt, vérifie ce commit avant de réutiliser
son SHA.
{% else %}
Laisse les changements dans la copie pour revue humaine, sans créer de commit, pousser de branche,
ouvrir de pull request ou modifier le ticket.
{% endif %}

## Compte rendu

Termine avec un résumé du résultat, les fichiers utiles à la revue, les écarts corrigés,
les vérifications effectivement exécutées et les éventuels points bloquants.
{% else %}
Le ticket ne contient pas de description. Indique les informations nécessaires et termine
le tour sans modifier les fichiers.
{% endif %}
