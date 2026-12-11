# Spécification — Plafond d’échecs consécutifs par ticket (GH-71)

**Branche de publication** `meloetta/GH-71`

**Créée le** 2026-12-11

**Statut** Prête pour la planification

**Entrée** GH-71 — Ajouter un plafond d’échecs consécutifs par ticket pour éviter les boucles infinies

## Scénarios et tests

### US1 — Plafonner les échecs consécutifs par ticket (P1)

Un opérateur laisse Meloetta orchestrer des tickets en autonomie. Lorsqu’un ticket entre dans une boucle d’échecs récurrents (erreur transitoire répétée de l’agent, inactivité répétée, échec répété de hook/synchronisation ou échec répété de la CI suivie), l’opérateur veut que Meloetta s’arrête automatiquement après un nombre maximal d’échecs consécutifs configuré, bascule le ticket en échec définitif avec un motif dédié et alerte l’opérateur, au lieu de consommer indéfiniment du temps machine et des quotas.

**Priorité** : C’est la valeur principale du ticket : empêcher les boucles infinies coûteuses sur un ticket défaillant tout en préservant le comportement historique lorsque aucun plafond n’est configuré.

**Test indépendant** : Configurer `agent.max_consecutive_failures: 3`, provoquer 3 échecs transitoires consécutifs (puis vérifier le même mécanisme sur 3 échecs CI suivis) et constater que les 2 premiers planifient une relance avec backoff tandis que le 3e fait passer le ticket en échec définitif `max_failures_reached`, empêche toute nouvelle relance et déclenche le signalement de blocage s’il est configuré.

**Scénarios d’acceptation** :

1. **Étant donné** un workflow configuré avec `agent.max_consecutive_failures: N` (`N >= 1`), **quand** un ticket subit `N - 1` échecs consécutifs (échecs transitoires d’exécution ou échecs CI suivis), **alors** Meloetta planifie chaque relance normalement avec le backoff exponentiel habituel.
2. **Étant donné** un ticket ayant déjà subi `N - 1` échecs consécutifs, **quand** un `N`-ième échec consécutif survient (échec transitoire ou échec CI suivi), **alors** Meloetta arrête les relances, bascule le ticket en échec définitif (`failed`) avec le motif `max_failures_reached`, journalise le blocage et déclenche le signalement de blocage GitHub si configuré.
3. **Étant donné** un ticket combinant un échec transitoire puis des échecs CI suivis jusqu’au total `N`, **quand** le `N`-ième échec survient, **alors** le compteur cumulé atteint le plafond et le ticket passe en échec définitif `max_failures_reached`.
4. **Étant donné** un workflow sans `agent.max_consecutive_failures`, **quand** un ticket subit des échecs transitoires ou CI répétés, **alors** le comportement historique illimité est conservé sans bascule automatique en `max_failures_reached`.

---

### US2 — Exclure les attentes non imputables au ticket et réinitialiser le compteur (P1)

Les suspensions de quota d’agent, les créneaux d’exécution occupés ou l’attente normale de la CI ne sont pas des échecs du ticket et ne doivent jamais épuiser le budget d’échecs consécutifs. À l’inverse, dès qu’un ticket aboutit à une remise prête pour revue ou locale, qu’une nouvelle révision humaine est demandée ou qu’une relance manuelle a lieu, le compteur repart à zéro.

**Priorité** : Indispensable pour éviter les faux positifs qui bloqueraient des tickets sains sous forte charge ou lors de rotations de quota, et pour garantir qu’un ticket ayant progressé retrouve son budget complet.

**Test indépendant** : Avec `agent.max_consecutive_failures: 2`, intercaler des suspensions de quota (`agent_quota_exhausted` / `agent_quota_wait`), des créneaux occupés (`slot_unavailable`) et plusieurs cycles d’attente CI (`ci_waiting`) entre des tentatives et vérifier que le compteur n’est pas incrémenté ; vérifier ensuite qu’une remise (`review_ready` ou `local_handoff`) suivie d’une nouvelle révision humaine ou d’une relance manuelle repart de zéro.

**Scénarios d’acceptation** :

1. **Étant donné** un ticket ayant déjà `N - 1` échecs consécutifs, **quand** une tentative rencontre un quota épuisé (`agent_quota_exhausted`), une attente de quota (`agent_quota_wait`), un créneau occupé (`slot_unavailable`) ou une attente normale de CI (`ci_waiting`), **alors** le compteur d’échecs consécutifs reste inchangé et le ticket n’est pas basculé en `max_failures_reached`.
2. **Étant donné** un ticket ayant accumulé des échecs consécutifs sous le plafond, **quand** une tentative aboutit à une PR prête pour revue (`review_ready`) ou à une remise locale réussie (`local_handoff` hors attente de publication), **alors** le compteur d’échecs consécutifs est réinitialisé à zéro.
3. **Étant donné** un ticket précédemment remis pour revue (`review_ready`) après plusieurs échecs, **quand** un relecteur demande une nouvelle révision en remettant le label de routage, **alors** le nouveau cycle démarre avec un compteur d’échecs consécutifs égal à zéro.
4. **Étant donné** un ticket retiré puis réarmé manuellement (retrait/réajout du label de routage, retrait du marqueur de remise locale, ou redémarrage après correction d’un blocage définitif), **quand** le ticket est relancé, **alors** il démarre avec un compteur d’échecs consécutifs égal à zéro.

---

### US3 — Configuration optionnelle, validation, rechargement à chaud et reprise après redémarrage (P1)

Un opérateur peut configurer, ajuster ou retirer `agent.max_consecutive_failures` dans `WORKFLOW.md` à chaud, sans risquer qu’une valeur invalide casse le service ni qu’un redémarrage en plein backoff remette à zéro un compteur déjà accumulé.

**Priorité** : Garantit la fiabilité opérationnelle en production (rechargement sûr et persistance de reprise cohérente).

**Test indépendant** : Valider le parsing pour l’absence du champ, les valeurs valides (`1`, `5`, etc.) et invalides (`0`, négatif, flottant, texte), tester le rechargement à chaud d’un plafond abaissé ou relevé sur un ticket en relance, et tester la persistance/restauration du compteur à travers un redémarrage via le fichier de reprise.

**Scénarios d’acceptation** :

1. **Étant donné** un `WORKFLOW.md` où `agent.max_consecutive_failures` est absent ou `null`, **quand** le workflow est chargé, **alors** le champ est désactivé (illimité).
2. **Étant donné** un `WORKFLOW.md` où `agent.max_consecutive_failures` vaut `0`, un entier négatif, un flottant ou une chaîne, **quand** le workflow est chargé ou rechargé, **alors** la configuration est rejetée avec un message explicite et un rechargement invalide conserve la configuration active précédente.
3. **Étant donné** un ticket en attente de relance (hors attente de CI) ayant déjà accumulé `K` échecs consécutifs, **quand** `WORKFLOW.md` est rechargé à chaud avec `agent.max_consecutive_failures` abaissé à une valeur `<= K`, **alors** le ticket passe directement en échec définitif `max_failures_reached` à l’échéance réconciliée sans lancer de nouvelle tentative ; à l’inverse, si le plafond est relevé ou supprimé, la relance se poursuit normalement.
4. **Étant donné** un ticket en relance ayant accumulé `K` échecs consécutifs et un redémarrage du service, **quand** Meloetta restaure l’état de reprise, **alors** le compteur `K` est restauré et le ticket bascule en `max_failures_reached` dès que le plafond configuré est atteint.

---

### US4 — Observabilité opérateur et documentation (P2)

Lorsqu’un ticket s’arrête parce qu’il a atteint son plafond d’échecs consécutifs, l’opérateur comprend immédiatement le motif dans le tableau de bord local, dans l’éventuel commentaire GitHub de blocage et dans la documentation utilisateur.

**Priorité** : Rend le nouveau garde-fou directement compréhensible et exploitable par l’opérateur sans lire le code source.

**Test indépendant** : Vérifier le libellé français de `max_failures_reached` dans le tableau de bord et dans le commentaire de blocage GitHub, et vérifier la documentation de `agent.max_consecutive_failures` et `max_failures_reached` dans `README.md`.

**Scénarios d’acceptation** :

1. **Étant donné** un ticket passé en échec définitif avec le motif `max_failures_reached`, **quand** l’opérateur consulte le tableau de bord local, **alors** le motif est affiché en français clair (« Plafond d’échecs consécutifs atteint »).
2. **Étant donné** `github_publish.blocked.comment: true` et un ticket bloqué pour `max_failures_reached`, **quand** le commentaire de blocage est publié sur l’issue GitHub, **alors** il affiche le libellé humain français et le code `max_failures_reached` avec le marqueur de déduplication habituel.
3. **Étant donné** un opérateur consultant `README.md`, **quand** il cherche comment limiter les boucles de relance, **alors** il trouve la syntaxe `agent.max_consecutive_failures`, les événements comptés/exclus, les règles de réinitialisation, la persistance de reprise et le motif `max_failures_reached`.

---

### Cas limites

- Si `agent.max_consecutive_failures: 1`, le tout premier échec transitoire ou échec CI suivi bascule immédiatement le ticket en échec définitif `max_failures_reached` sans aucune relance.
- Un arrêt gracieux (`shutdown`) qui interrompt une tentative en cours (`attempt_interrupted`) ne compte pas comme un échec du ticket et conserve le compteur actuel dans l’état de reprise.
- Une indisponibilité temporaire de lecture API GitHub lors du suivi CI (`ci_check_unavailable`) ou lors de la réconciliation d’une relance (`issue_refresh_failed` avant lancement) ne compte pas comme un échec du ticket.
- Un tour terminé proprement en continuation (`continuation`), un relais vers un agent capable de publier (`publication_agent_required`) et une détection de conflit de fusion avec la branche de base (`pr_merge_conflict`) ne comptent pas comme un échec du ticket.
- Un fichier de reprise existant créé par une version antérieure (sans champ `consecutive_failures`) reste lisible et initialise ce compteur à `0`.
- Si le ticket est en attente de CI (`ci_waiting`) lorsque le plafond est abaissé à chaud, le suivi de CI en cours va à son terme : si la CI réussit (`review_ready`), le ticket est remis normalement et le compteur est réinitialisé ; si la CI échoue, le ticket passe en `max_failures_reached`.
- Si un ticket atteint le plafond pendant l’arrêt gracieux du service (`shutdown`), il n’est pas ré-enfilé pour relance et aucun signalement GitHub n’est tenté pendant l’arrêt.
- Si un ticket retiré (`withdrawn`) ou fermé est réconcilié après redémarrage ou rechargement à chaud, il est retiré/nettoyé normalement sans être marqué en `max_failures_reached` ni signalé comme bloqué.

## Exigences

### Exigences fonctionnelles

- **FR-001** Le schéma de configuration `agent` du workflow DOIT accepter un champ optionnel `max_consecutive_failures` représentant le nombre maximal d’échecs consécutifs autorisés par ticket avant échec définitif. L’absence du champ (ou `null`) signifie qu’aucun plafond n’est appliqué.
- **FR-002** La validation du workflow DOIT exiger un entier strictement positif (`>= 1`) lorsque `agent.max_consecutive_failures` est renseigné et rejeter `0`, les valeurs négatives, non entières ou non numériques avec une erreur explicite.
- **FR-003** Le rechargement à chaud du workflow DOIT appliquer immédiatement toute modification valide de `agent.max_consecutive_failures` et conserver la configuration précédente si le fichier modifié est invalide.
- **FR-004** L’orchestrateur DOIT maintenir un compteur d’échecs consécutifs par ticket, initialisé à `0` lors d’un nouveau lancement, et l’incrémenter à chaque échec transitoire d’exécution (y compris tentative bloquée/stalled, erreur transitoire de hook ou de synchronisation de copie) ainsi qu’à chaque échec CI suivi (ou divergence de publication entraînant une relance d’échec dans le suivi de revue).
- **FR-005** L’orchestrateur NE DOIT PAS incrémenter le compteur d’échecs consécutifs lors des événements qui ne sont pas des échecs du ticket : épuisement ou attente de quota (`agent_quota_exhausted`, `agent_quota_wait`), créneau occupé (`slot_unavailable`), attente normale de CI (`ci_waiting`), indisponibilité temporaire de contrôle CI (`ci_check_unavailable`), erreur de rafraîchissement tracker avant lancement, relance de continuation propre (`continuation`), passage à un agent de publication (`publication_agent_required`), conflit de fusion avec la branche de base (`pr_merge_conflict`) ou interruption due à l’arrêt du service (`attempt_interrupted`).
- **FR-006** Lorsque le compteur d’échecs consécutifs d’un ticket atteint ou dépasse `agent.max_consecutive_failures`, l’orchestrateur DOIT arrêter les relances de ce ticket, le basculer en échec définitif (`failed`) avec le motif dédié `max_failures_reached`, enregistrer un événement journalisé structuré, mettre à jour le tableau de bord (en clôturant `awaiting_review` si l’échec provient du suivi CI), bloquer le ticket en mémoire et déclencher le signalement de blocage GitHub (`github_publish.blocked`) lorsqu’il est configuré.
- **FR-007** Si un ticket en attente de relance (hors suivi CI actif) a déjà un compteur supérieur ou égal au plafond après un rechargement à chaud ou une restauration de reprise, l’orchestrateur DOIT le basculer en `max_failures_reached` après vérification d’éligibilité sans lancer de nouvelle tentative.
- **FR-008** Le compteur d’échecs consécutifs DOIT être réinitialisé à `0` dès qu’une tentative aboutit à une remise réussie (`review_ready` ou `local_handoff` hors publication), lors d’un retrait suivi d’une nouvelle éligibilité, lors d’une nouvelle demande de révision humaine ou lors d’une relance manuelle.
- **FR-009** L’état de reprise persistant (`.meloetta-recovery-*.json`) DOIT sérialiser et restaurer le compteur d’échecs consécutifs des relances (y compris pour les tentatives interrompues) en restant rétrocompatible avec les fichiers existants sans ce champ (valeur par défaut `0`).
- **FR-010** Le tableau de bord (`dashboard/src/labels.js`), le formateur de commentaire de blocage GitHub (`src/adapters/github/publish/blocked.rs`) et `README.md` DOIVENT documenter et afficher le libellé français clair du motif `max_failures_reached` ainsi que le réglage `agent.max_consecutive_failures`.

### Entités clés

- **Plafond d’échecs consécutifs (`max_consecutive_failures`)** : Politique optionnelle rattachée à la configuration `agent`, entière strictement positive (`>= 1`) ou absente (illimitée).
- **Compteur d’échecs consécutifs (`consecutive_failures`)** : Entier non négatif transporté par l’état d’exécution et de relance d’un ticket (et persisté dans les entrées de reprise), incrémenté uniquement sur les échecs imputables au ticket et remis à zéro lors d’une remise réussie ou d’un nouveau cycle manuel/de révision.
- **Motif de blocage (`max_failures_reached`)** : Code de motif définitif émis lorsque le compteur atteint le plafond configuré, exposé dans les journaux, le tableau de bord et le signalement GitHub.

## Critères de réussite

### Résultats mesurables

- **SC-001** Avec `agent.max_consecutive_failures: N`, 100 % des tickets subissant `N` échecs consécutifs (transitoires, CI suivis ou mixtes) s’arrêtent exactement au `N`-ième échec avec le statut définitif `failed` et le motif `max_failures_reached`, avec `0` tentative supplémentaire lancée.
- **SC-002** Sans `agent.max_consecutive_failures`, 100 % des scénarios de relance existants conservent leur comportement sans limite.
- **SC-003** Les événements exclus (quotas, créneaux occupés, `ci_waiting`, `ci_check_unavailable`, interruption d’arrêt) produisent `0` incrément du compteur d’échecs consécutifs.
- **SC-004** Après une remise réussie (`review_ready` ou `local_handoff`) suivie d’une nouvelle révision ou d’une relance manuelle, le ticket dispose à nouveau de l’intégralité de son budget de `N` échecs consécutifs.
- **SC-005** Un redémarrage de Meloetta en cours de relance conserve le compteur exact dans l’état de reprise et déclenche `max_failures_reached` au bon seuil sans réinitialisation intempestive.

## Hypothèses et conformité

- **Choix du code de motif** : Le ticket mentionne `attempt_limit_reached` en contexte général et `max_failures_reached` comme exemple de motif dédié dans le comportement attendu. Le code `max_failures_reached` est retenu comme identifiant canonique unique car il reflète précisément la sémantique du champ `agent.max_consecutive_failures` (les tentatives interrompues par quota, créneau ou attente CI ne sont pas comptées).
- **Libellé humain** : `Plafond d’échecs consécutifs atteint` est utilisé de façon cohérente dans `dashboard/src/labels.js` et dans `src/adapters/github/publish/blocked.rs`.
- **Interaction avec GH-70 (`github_publish.blocked`)** : Le basculement en échec définitif `max_failures_reached` réutilise directement le mécanisme existant de blocage en mémoire (`self.blocked`) et de signalement best-effort sur l’issue GitHub (`report_blocked`), sans introduire de nouvelle écriture hors périmètre. Pour une relance manuelle après `max_failures_reached`, l’opérateur corrige la cause, retire le label de blocage s’il est configuré, et redémarre le service (conformément au flux documenté dans `README.md`).
- **Exigences [Symphony](../../SPEC.md) couvertes** : §5.3.5 (`agent`), §5.5 (validation du workflow), §6.2 (rechargement à chaud), §7.1–§7.4 (états d’orchestration et reprise), §8.4 (relance, backoff et persistance de reprise), §13.1 (journalisation structurée), §14.1–§14.4 (classes d’échec, reprise et intervention opérateur), §17.1 et §17.4 (matrice de validation).
