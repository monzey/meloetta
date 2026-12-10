# Spécification — Intégrer l’adaptateur Grok CLI

**Branche** — `meloetta/GH-43` · **Date** — 2026-12-10 · **Statut** — Validée pour la planification

**Entrée** — GH-43 et [Symphony](../../SPEC.md) §§ 3.2, 4.1.6, 4.1.8, 5.3, 5.5, 6, 7.3–7.4, 8.4, 9.2, 10.3, 10.5, 10.7, 11.5, 12, 13, 15.2–15.3 et 17.4–17.6.

## Scénarios utilisateur et tests

### US1 — Sélectionner et exécuter Grok dans un workflow (P1)

L’opérateur sélectionne Grok comme agent principal ou agent de secours d’un workflow et ajuste au besoin ses options (exécutable, délais, modèle, politique de permissions et bac à sable). Les workflows existants conservent Codex par défaut. Un rechargement du workflow applique les changements aux tentatives suivantes.

**Pourquoi cette priorité** — C’est le point d’entrée qui autorise le service à lancer et contrôler une tentative Grok en mode non interactif.

**Test indépendant** — Charger un workflow sans moteur explicite, puis avec Grok en moteur principal et en agent de secours. Vérifier le refus des configurations invalides (agent inconnu, doublon, délai de tour non positif, exécutable indisponible, mode de permission invalide). Lancer un faux exécutable Grok et vérifier qu’il reçoit le prompt rendu dans la copie du ticket sans recevoir aucun jeton GitHub et sans mémoire inter-sessions.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow sans section agent explicite, **quand** le workflow est chargé, **alors** Codex reste sélectionné par défaut.
2. **Étant donné** un workflow configurant Grok comme agent principal ou de secours avec un exécutable absent ou non exécutable, **quand** le service démarre ou recharge le workflow, **alors** un diagnostic explicite identifie l’exécutable indisponible.
3. **Étant donné** un workflow configurant Grok et un ticket éligible, **quand** la tentative démarre, **alors** l’agent reçoit le prompt rendu dans la copie du ticket via un fichier temporaire protégé hors de la copie, sans mémoire inter-sessions et sans aucun jeton GitHub du service.

---

### US2 — Suivre l’exécution, les métriques et la bascule sur quota (P1)

L’opérateur suit le démarrage de session, la progression, les compteurs de tokens et la durée d’une tentative Grok dans les journaux et le tableau de bord. Les échecs sont classés distinctement (authentification manquante, refus de permission, quota épuisé avec éventuelle échéance de réinitialisation, erreur temporaire ou définitive, délai de tour, inactivité, annulation). Sur quota épuisé, un autre agent disponible poursuit la tentative dans la même copie.

**Pourquoi cette priorité** — La fiabilité de l’orchestration et l’observabilité en continu dépendent de la classification exacte des événements et des pannes.

**Test indépendant** — Exécuter un faux agent Grok pour chaque scénario : réussite avec compteurs de tokens, réussite sans compteurs, authentification absente, refus de permission, quota épuisé avec et sans échéance, erreur temporaire, flux incomplet, annulation, délai de tour dépassé et inactivité. Vérifier les événements émis, les cumuls globaux et par agent, les motifs affichés et la bascule vers un autre agent dans la même copie.

**Scénarios d’acceptation** :

1. **Étant donné** une tentative Grok qui diffuse un identifiant de session, des étapes et un résultat avec consommation de tokens, **quand** la tentative s’exécute puis se termine, **alors** le démarrage, l’activité, la durée et les compteurs de tokens sont enregistrés et attribués à Grok dans les journaux et le tableau de bord.
2. **Étant donné** une tentative Grok qui signale une authentification manquante ou un refus de permission (y compris avec un code de sortie nul), **quand** la tentative se termine, **alors** Meloetta la classe comme échec définitif distinct et ne procède pas à la remise locale.
3. **Étant donné** un workflow avec plusieurs agents et une tentative Grok qui signale un quota ou une limite d’usage épuisée, **quand** l’échec est traité, **alors** Grok est suspendu jusqu’à l’échéance annoncée (ou le délai par défaut) et le premier agent de secours disponible reprend la même copie.
4. **Étant donné** une tentative Grok inactive au-delà de son délai d’inactivité ou annulée, **quand** le délai ou l’annulation survient, **alors** le groupe de processus de la tentative est arrêté proprement et une relance s’applique en cas d’inactivité.

---

### US3 — Publier, suivre la revue GitHub ou remettre la copie localement (P1)

Avec la publication GitHub activée, Grok utilise le canal local sécurisé partagé avec Antigravity pour publier la PR, lire les retours de revue et demander la remise en revue après réussite de la CI, sans jamais recevoir les jetons GitHub. Sans publication configurée, la tentative remet la copie localement à l’opérateur avec le marqueur persistant.

**Pourquoi cette priorité** — Grok doit offrir la même parité fonctionnelle qu’Antigravity pour participer indifféremment comme agent principal ou de secours dans un workflow complet.

**Test indépendant** — Exécuter Grok avec publication activée (avec et sans revue) via un faux agent qui appelle la commande locale de publication : vérifier que les outils `github_publish`, `github_review_feedback` et `github_handoff` fonctionnent, que le canal est supprimé en fin de tentative et que les jetons GitHub restent absents de l’environnement. Exécuter ensuite sans publication et vérifier le marqueur de remise locale.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow Grok avec `github_publish` actif, **quand** la tentative démarre, **alors** le prompt contient les instructions du canal local d’outils GitHub, les jetons GitHub restent confinés au processus Meloetta et l’agent peut appeler `github_publish` (plus `github_review_feedback` et `github_handoff` si la revue est active).
2. **Étant donné** un workflow Grok avec `github_publish` actif qui termine sans publication réussie, **quand** le processus se ferme, **alors** la copie n’est pas marquée comme remise locale et une relance appropriée est planifiée.
3. **Étant donné** un workflow Grok sans `github_publish`, **quand** la tentative se termine avec succès, **alors** le marqueur de remise locale est enregistré et suspend toute nouvelle tentative jusqu’au réarmement par l’opérateur.

---

### US4 — Observer Grok dans le tableau de bord et consulter la documentation (P2)

L’opérateur reconnaît Grok dans toutes les vues du tableau de bord (tentatives actives, relances, bascules, motifs d’échec et métriques par agent) et dispose d’une documentation claire pour installer, authentifier, configurer et encadrer les permissions headless de Grok.

**Pourquoi cette priorité** — Rend l’intégration directement exploitable et diagnostiquable en production.

**Test indépendant** — Rendre les composants du tableau de bord avec des instantanés incluant Grok (tentative active, relance, bascule sur quota, ventilation des métriques par agent, motifs Grok) et vérifier les libellés affichés. Relire la documentation d’exploitation dans `README.md`.

**Scénarios d’acceptation** :

1. **Étant donné** un instantané du tableau de bord contenant une tentative, une relance, une bascule ou des métriques attribuées à Grok, **quand** l’interface est rendue, **alors** elle affiche le libellé `Grok` et les libellés dédiés des motifs d’erreur.
2. **Étant donné** la documentation utilisateur, **quand** l’opérateur la consulte, **alors** il y trouve les prérequis d’installation, l’authentification (`grok login` / clé API), la configuration YAML (`agent.kind`, `agent.fallback`, `grok:`) et la politique de permissions headless.

### Cas limites

- Une sortie de processus à zéro accompagnée d’un refus de permission en mode headless, d’un résultat en erreur ou d’un flux sans événement final `result` est traitée comme un échec et jamais comme une réussite.
- Le fichier temporaire portant le prompt est créé hors de la copie du ticket avec des droits restreints au propriétaire et supprimé en fin de tentative, même en cas d’erreur, de délai dépassé ou d’annulation.
- Une échec d’authentification combiné à un signal de quota conserve la priorité de l’authentification.
- Un échec d’une commande exécutée par l’agent durant son travail normal (par exemple un test qui échoue) ne doit pas être confondu avec un refus de permission headless.
- Un échec de lecture du tracker après une exécution locale réussie sans publication ne perd pas la remise locale.
- Si `grok.stall_timeout_ms` vaut `0` ou une valeur négative, la détection d’inactivité est désactivée pour Grok sans affecter les autres agents.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le workflow DOIT accepter `grok` dans `agent.kind` et `agent.fallback`, en conservant `codex` par défaut et la règle d’unicité de la liste de préférence.
- **FR-002** — Le workflow DOIT accepter une section optionnelle `grok:` avec les valeurs par défaut `executable: grok`, `turn_timeout_ms: 3600000`, `stall_timeout_ms: 300000` et les champs optionnels `model`, `permission_mode` et `sandbox`. `turn_timeout_ms` DOIT être strictement positif, `stall_timeout_ms` DOIT désactiver le contrôle d’inactivité s’il est inférieur ou égal à zéro, et les valeurs optionnelles invalides ou vides DOIVENT être rejetées au chargement.
- **FR-003** — L’exécutable Grok (nom dans le `PATH` ou chemin absolu exécutable) DOIT être validé au précontrôle de démarrage et lors du rechargement à chaud du workflow dès que Grok figure dans la liste de préférence.
- **FR-004** — L’adaptateur Grok DOIT lancer l’exécutable directement sans shell, dans son propre groupe de processus (avec arrêt propre SIGTERM puis SIGKILL en cas d’annulation ou de délai dépassé), dans le répertoire canonique de la copie du ticket, avec la mémoire inter-sessions désactivée (`--no-memory`) et les options configurées (`model`, `permission_mode`, `sandbox`).
- **FR-005** — L’environnement du processus Grok DOIT être filtré sur liste blanche afin d’exclure tout jeton GitHub du service (jeton du tracker, `MELOETTA_GITHUB_TOKEN`, `MELOETTA_GITHUB_PUBLISH_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN`) tout en préservant les variables nécessaires au CLI et à son authentification locale (`HOME`, `GROK_HOME`, `XAI_API_KEY`, certificats, variables XDG).
- **FR-006** — Le prompt rendu DOIT être transmis via un fichier temporaire créé hors de la copie du ticket avec permissions `0600` (passé par `--prompt-file`) et nettoyé en fin de tentative.
- **FR-007** — L’adaptateur Grok DOIT lire le flux NDJSON de sortie structurée (`--output-format stream-json`) et `stderr` jusqu’à la fin, émettre le démarrage de session dès réception de l’identifiant, émettre l’activité à chaque étape/progression, émettre les métriques dès présence de compteurs de tokens exploitables et distinguer authentification manquante, refus de permission, quota épuisé (avec échéance de réinitialisation si annoncée), échec temporaire, échec définitif, délai de tour dépassé et inactivité.
- **FR-008** — Le canal Unix local `meloetta agent-tool <socket> <outil> '<JSON>'` DOIT être mutualisé entre Antigravity et Grok. Avec `github_publish` actif, il expose `github_publish` (et `github_review_feedback` / `github_handoff` lorsque `github_publish.review` est actif) sans exposer les jetons GitHub à l’agent ; sans `github_publish`, la fin normale applique la remise locale persistante (`.git/meloetta-local-handoff`).
- **FR-009** — Les journaux (`agent_kind`), les métriques globales et ventilées par agent, la bascule sur quota et le tableau de bord DOIVENT prendre en charge Grok, y compris le libellé `Grok` et les libellés français des motifs dédiés.
- **FR-010** — La documentation (`README.md`) DOIT décrire l’installation, l’authentification (`grok login` et `XAI_API_KEY`), la configuration YAML (`agent.kind`, `agent.fallback`, `grok:`) et la politique de permissions headless de Grok.

### Entités principales

- **Configuration Grok** — Exécutable, délais de tour et d’inactivité, et options facultatives (modèle, mode de permissions, bac à sable) rattachées au workflow.
- **Canal d’outils local** — Socket Unix éphémère par tentative et instructions associées permettant aux agents CLI sans outils dynamiques natifs d’appeler les opérations GitHub de Meloetta.
- **Session Grok** — Processus isolé, fichier de prompt éphémère, identifiant de session, flux d’activité, compteurs de tokens et issue classée.

## Critères de réussite

### Résultats mesurables

- **SC-001** — Un workflow sélectionnant `agent.kind: grok` ou `agent.fallback: [antigravity, grok]` démarre avec un exécutable valide et renvoie un diagnostic explicite si l’exécutable est absent ou non exécutable, au démarrage comme au rechargement.
- **SC-002** — Lors des tests de contrat, le faux exécutable Grok reçoit le prompt complet via un fichier temporaire `0600` hors de la copie, s’exécute dans la copie du ticket sans recevoir aucun jeton GitHub et supprime le fichier temporaire à l’issue de la tentative.
- **SC-003** — Les tests automatisés couvrent 100 % des scénarios requis : remise locale, publication et revue via `meloetta agent-tool`, annulation, délai de tour, inactivité (`stall_timeout_ms`), refus de permission, authentification manquante, quota épuisé avec bascule vers un autre agent et collecte des métriques (tokens et durée).
- **SC-004** — Le tableau de bord affiche `Grok` pour les tentatives actives, les relances, les bascules sur quota et la ventilation des métriques par agent, et toutes les suites de validation (`cargo test --locked`, tests/build du dashboard et `nix build`) passent.

## Hypothèses

- L’installation de la CLI Grok Build (`grok`) et son authentification (`grok login` ou `XAI_API_KEY`) relèvent de l’opérateur.
- La CLI Grok Build cible le format `--output-format stream-json` documenté dans la version installée (`1.0.106`), émettant des événements NDJSON `system`/`init`, `user`, `thinking`, `assistant`, `tool_call`, `retry` et `result` (avec `usage` en camelCase et compatibilité snake_case).
- Aucune nouvelle dépendance Rust ou JavaScript n’est nécessaire : les briques existantes (`tokio`, `serde_json`, `tempfile`, `time`, `libc`, SolidJS) couvrent l’ensemble des besoins.
