# Spécification — Suivre la CI des PR (GH-32)

**Créée le** 2026-12-10
**Entrée** GH-32, suite de la validation des PR et du tableau de bord

## Scénarios et tests

### US1 — Suivre une validation pendant que le créneau est libre (P1)

Après publication, le tableau de bord affiche la dernière observation pour la PR et le SHA publiés. Meloetta peut lancer un autre ticket pendant l’attente.

**Test indépendant** — Publier un SHA, simuler un run absent puis en cours et vérifier qu’un autre ticket peut occuper le créneau alors que le premier est toujours suivi.

### US2 — Remettre en revue après réussite (P1)

Meloetta vérifie la réussite du workflow configuré et reprend les contrôles de passage en revue. Il prépare la même PR et retire le label de routage. Le ticket reste ouvert et sa copie est conservée.

**Test indépendant** — Simuler une réussite, puis répéter le résultat. La remise a lieu une fois et aucune session supplémentaire ne démarre. Si le SHA change, la réussite de l’ancien SHA ne déclenche aucune mutation.

### US3 — Reprendre après échec définitif (P2)

Le tableau de bord montre l’échec. La reprise suit le délai et la politique de validation habituels. L’agent reçoit le SHA exact et le lien du run concerné.

**Test indépendant** — Simuler une panne temporaire de GitHub, puis un échec du workflow. Seul l’échec observé déclenche une reprise avec les informations du run.

### Cas limites

- Un run absent ou en cours prolonge l’attente. Une lecture indisponible conserve la dernière observation et décale le prochain contrôle.
- Une réussite d’un autre workflow, d’une autre PR ou d’un autre SHA ne permet aucune remise.
- Si le SHA change, Meloetta arrête de suivre l’ancienne publication et laisse le flux de reprise vérifier la nouvelle version. Une PR fermée ou hors périmètre bloque la remise.
- Un ticket devenu inéligible ne déclenche ni reprise ni nouvelle remise. Un ticket terminal suit la politique de nettoyage existante.

## Exigences

- **FR-001** Après publication vérifiée, Meloetta suit le workflow configuré pour la PR et le SHA vérifiés. Le tableau de bord montre l’état observé, son horodatage et le lien du run disponible.
- **FR-002** Pendant l’attente, le ticket conserve sa réservation et libère le créneau agent. Le suivi se poursuit en présence d’un autre agent actif. Les contrôles respectent les délais de relance et les limites GitHub.
- **FR-003** La réussite déclenche les contrôles et la transition existants pour la PR et le SHA correspondants. Réobserver le même résultat ne répète pas la transition.
- **FR-004** L’échec définitif est exposé et déclenche la politique de reprise existante. Une reprise reçoit le SHA et le lien du run en échec.
- **FR-005** Une erreur temporaire de GitHub prolonge le suivi à cadence bornée, en conservant la dernière observation. Un changement de SHA, de périmètre ou d’éligibilité empêche la remise de la version devenue obsolète.

### Entités

- **Publication vérifiée** — PR ouverte du ticket, SHA publié et workflow exigé par la configuration.
- **Observation de CI** — État observé de la publication, instant d’observation et lien du run s’il est disponible.

## Critères de réussite

- **SC-001** Zéro session supplémentaire pour un ticket durant des observations successives d’un run absent ou en cours, même pendant le traitement d’un second ticket.
- **SC-002** Une seule transition en revue après réussite du SHA vérifié, et zéro mutation fondée sur le résultat d’un ancien SHA.
- **SC-003** Une panne de lecture déclenche zéro reprise de l’agent. Un échec définitif du run déclenche une reprise planifiée avec le SHA et le lien d’échec.

## Hypothèses et conformité

- Les workflows activant la remise en revue bénéficient du suivi. Après redémarrage, la reprise reste pilotée par le tracker et la copie, avec l’outil de remise existant.
- Le passage par l’agent reste possible dans la tentative de publication. Après sa sortie, le suivi appartient à Meloetta.
- [Symphony](../../SPEC.md) §7 et §8.2–8.5 encadrent la réservation, la concurrence et les relances. §9 encadre la conservation de la copie, §11.5 les opérations côté hôte et §17.4 et §17.6 les vérifications.
