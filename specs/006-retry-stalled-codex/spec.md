# Détecter et relancer les sessions Codex inactives

**Ticket** — GH-8 · **Branche Git** — `main` · **Création** — 2026-12-09

**Statut** — Validée pour la planification

**Demande** — Libérer une tentative Codex inactive et permettre au ticket de reprendre automatiquement.

## Scénarios utilisateur et tests

### Scénario 1 — Reprendre après une période d’inactivité (P1)

L’opérateur règle la durée maximale d’inactivité dans le workflow. Un ticket éligible reprend
automatiquement après l’arrêt effectif d’une tentative devenue silencieuse.

**Test indépendant** — Lancer un agent simulé avec un délai court et contrôler séparément l’écoulement
du temps, l’arrivée d’événements et la confirmation de fin.

1. Quand la tentative n’émet aucun événement, le premier cycle où le temps depuis son lancement
   dépasse le seuil demande l’arrêt. À égalité avec le seuil, la tentative continue.
2. Un événement reçu en cours de tentative reporte le seuil d’inactivité à partir de sa réception.
3. Tant que l’arrêt reste en cours, la tentative conserve son créneau. Après sa fin, une seule relance
   est planifiée avec le délai prévu pour les échecs. À échéance, un ticket encore éligible reprend dans
   son espace.
4. Avec zéro ou une valeur négative, dépasser le délai habituel ne déclenche aucun arrêt pour inactivité.

### Cas limites

- La tentative peut devenir inactive avant d’obtenir un identifiant de session.
- Un événement d’une autre tentative ne change pas le délai de la tentative active.
- Un retrait confirmé pendant l’arrêt suit les règles existantes de retrait et de nettoyage.
- Une publication déjà confirmée conserve son résultat en cas d’arrêt pour inactivité.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le workflow accepte le réglage entier `codex.stall_timeout_ms`, en millisecondes.
  Sa valeur par défaut est 300 000. Toute valeur inférieure ou égale à zéro désactive ce contrôle.
  **[Symphony §5.3.6, §6](../../SPEC.md#536-codex-object).**
- **FR-002** — À chaque cycle, l’orchestrateur mesure l’inactivité de la tentative courante
  depuis le lancement ou, dès réception d’un événement Codex de cette tentative, depuis le plus récent.
  Un dépassement strict du seuil actif déclenche une demande d’arrêt.
  **[Symphony §8.5](../../SPEC.md#85-active-run-reconciliation), [§10.6](../../SPEC.md#106-timeouts-and-error-mapping).**
- **FR-003** — La demande d’arrêt pour inactivité garde la tentative et son créneau occupés
  jusqu’à la confirmation de fin. La fin déclenche une relance pour échec transitoire
  avec le motif d’inactivité, sauf retrait confirmé ou publication déjà confirmée.
  Les règles existantes de délai, de relecture, d’éligibilité et de réutilisation de l’espace s’appliquent.
  **[Symphony §8.4–8.5](../../SPEC.md#84-retry-and-backoff).**
- **FR-004** — Le contrôle d’inactivité coexiste avec les délais de réponse et de silence du flux
  appliqués par l’adaptateur. **[Symphony §10.6](../../SPEC.md#106-timeouts-and-error-mapping).**

### Entités principales

- **Tentative** — Exécution d’un ticket avec un instant de lancement, une éventuelle dernière activité et un motif d’arrêt.
- **Événement d’activité** — Message reçu de Codex et associé à sa tentative.
- **Relance** — Nouvelle tentative d’un ticket, avec une échéance et un motif.

## Critères de réussite

- **SC-001** — Dans un essai à seuil de 200 ms, le premier contrôle après dépassement demande l’arrêt
  si aucun événement n’est arrivé. Une activité reçue à 150 ms repousse le premier arrêt autorisé au-delà de 350 ms.
- **SC-002** — Après plusieurs cycles avec arrêt en cours, aucune autre tentative ne démarre. Une fois la fin
  confirmée pour une première tentative inactive, un ticket toujours éligible peut reprendre une fois le
  délai de 10 s écoulé.
- **SC-003** — Avec le réglage omis, le seuil est de cinq minutes. Avec zéro ou une valeur négative,
  aucun arrêt pour inactivité ne se produit pendant un essai dépassant cinq minutes.

## Hypothèses et périmètre

- Le lancement correspond à la prise du créneau, qui déclenche la préparation de la copie puis le démarrage de Codex.
- L’activité est une réception de message du protocole Codex sur sa sortie standard. Les diagnostics et
  la fin de la tentative ne prolongent pas le délai.
- Le MVP garde un seul créneau. La matrice de validation suit [Symphony §17.4](../../SPEC.md#174-orchestrator-dispatch-reconciliation-and-retry).
