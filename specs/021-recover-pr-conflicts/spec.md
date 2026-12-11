# Spécification — Reprendre une PR en conflit (GH-42)

**Branche de publication** `meloetta/GH-42`

**Créée le** 2026-12-11

**Entrée** GH-42

## Scénarios et tests

### US1 — Distinguer un conflit d’une attente (P1)

L’opérateur voit pourquoi une PR vérifiée ne peut pas lancer sa CI.

**Test indépendant** — Simuler des réponses de calcul en cours, de conflit confirmé et de changement de SHA pour une PR ouverte suivie.

1. Quand GitHub calcule encore la fusion, le ticket reste en suivi sans lancer d’agent.
2. Quand GitHub confirme un conflit sur le SHA suivi, le tableau de bord et les journaux indiquent le conflit avec la branche de base.
3. Quand le SHA publié a changé, aucun conflit attribué à l’ancien SHA ne déclenche de reprise de résolution.

### US2 — Résoudre le conflit avec la base disponible localement (P1)

L’agent reprend la même copie et peut résoudre le conflit hors ligne.

**Test indépendant** — Faire diverger la base distante du clone de l’opérateur, provoquer une erreur temporaire de récupération, puis rétablir l’accès.

1. Lors d’un échec temporaire, la copie reste intacte, aucun agent ne démarre et Meloetta réessaie après un délai.
2. Après récupération, la reprise suit le délai habituel. L’agent fusionne la base fournie, préserve les changements des deux côtés, vérifie les changements puis republie et demande la remise de la même PR.
3. Le commit de fusion conserve le commit publié comme ancêtre et peut être poussé en avance rapide. L’agent travaille sans accès au jeton de publication.

### Cas limites

- La réponse de calcul en cours prime sur un signal de conflit simultané.
- Une base déplacée entre la lecture de la PR et la récupération peut nécessiter un nouveau contrôle.
- Une PR fermée, sortie du périmètre ou dont le ticket est devenu inéligible suit les règles existantes.
- Un nouveau conflit après republication suit à nouveau la politique de backoff habituelle.

## Exigences

- **FR-001** La remise demandée par l’agent et le suivi autonome distinguent le calcul en cours et le conflit confirmé, avant de chercher un run CI et après vérification de la publication.
- **FR-002** Le conflit confirmé apparaît avec un motif explicite dans les journaux et le tableau de bord.
- **FR-003** Meloetta met à disposition la base distante dans la copie du ticket. Les identifiants restent côté hôte et le dépôt source de l’opérateur reste intact.
- **FR-004** Une erreur temporaire de récupération laisse la copie utilisable et déclenche un nouveau contrôle avec backoff, sans lancer l’agent.
- **FR-005** La résolution est une reprise de travail après backoff. Elle demande une fusion préservant l’historique publié et les modifications des deux côtés, les vérifications du workflow, la republication et la remise sur la même PR.
- **FR-006** Les autres résultats de suivi conservent leurs effets existants.

### Entités

- **Conflit de fusion** — Publication vérifiée, branche de base et révision de base observée.
- **Base synchronisée** — Révision de la branche distante disponible dans la copie pour la résolution.

## Critères de réussite

- **SC-001** Pour les réponses de calcul en cours ou un SHA devenu obsolète, zéro reprise de résolution. Pour un conflit confirmé, un motif visible et une reprise planifiée après synchronisation.
- **SC-002** Pendant une panne de récupération, zéro démarrage d’agent et zéro modification du dépôt source ou de la référence précédemment importée.
- **SC-003** La reprise peut produire hors ligne un commit descendant de la publication existante et de la base synchronisée, puis republier sur la même PR.

## Hypothèses et conformité

- La synchronisation intervient à la détection d’un conflit sur une publication suivie par l’option de remise en revue.
- Les délais de retry, le choix de l’agent, l’éligibilité et la réservation par ticket suivent la politique en place.
- [Symphony](../../SPEC.md) §8.4–8.5, §9.5, §11.5, §12.3, §13, §15.3 et §17.4–17.6 encadrent la reprise, la copie, les outils côté hôte, la visibilité, les secrets et les tests.
