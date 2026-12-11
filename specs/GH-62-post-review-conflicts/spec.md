# Spécification — Détecter les conflits après la remise en revue (GH-62)

**Branche de publication** `meloetta/GH-62`

**Créée le** 2026-12-11

**Statut** Prête pour la planification

**Entrée** GH-62

## Scénarios et tests

### US1 — Reprendre une PR devenue conflictuelle (P1)

L’opérateur peut laisser plusieurs PR en revue pendant que la branche de base avance.

**Test indépendant** — Remettre deux PR Meloetta ciblant `main` en revue et simuler la fusion de la première, puis un conflit confirmé sur la seconde.

1. Pendant le calcul de GitHub, la seconde PR reste en revue et aucun agent ne démarre.
2. Lorsque GitHub confirme le conflit sur la publication suivie, Meloetta réactive le ticket, remet la même PR en brouillon et reprend la même copie après le délai de relance. L’opérateur n’a aucune action à effectuer sur l’issue.
3. La correction est publiée sur cette PR. La remise attend la réussite de la CI du nouveau commit avant de retirer le label de routage.

### Cas limites

- Une PR fusionnée, fermée, hors du périmètre du workflow ou dont la publication locale a changé ne déclenche pas de reprise.
- Un ticket terminal, bloqué par une dépendance ou privé d’un autre label requis reste inéligible.
- Une panne temporaire de lecture, de synchronisation ou de remise en brouillon est suivie d’un nouveau contrôle. Une révision manuelle ou une relance existante conserve le même mécanisme de réservation par ticket.

## Exigences

### Exigences fonctionnelles

- **FR-001** Meloetta continue à vérifier les PR ouvertes et prêtes pour revue issues de ses publications, y compris après un redémarrage avec la même copie de travail.
- **FR-002** Un conflit confirmé pour la publication actuelle est le seul motif de reprise automatique après la remise. Le calcul en cours et les erreurs de lecture laissent le prochain contrôle possible.
- **FR-003** La reprise réutilise la copie, la synchronisation de la base et les délais de relance existants. Elle respecte les autres conditions d’éligibilité du ticket ainsi que les limites de concurrence.
- **FR-004** Meloetta réactive le label de routage et repasse la PR en brouillon pour republier la correction sur la même PR. Le nouveau commit repasse par la validation CI avant la remise en revue.
- **FR-005** Une tentative de réactivation interrompue peut reprendre sans lancer deux agents pour le même ticket ni changer de PR.

### Entités

- **Publication remise en revue** — Issue, PR, branche de base et révision publiée correspondant à la copie Meloetta.
- **Réactivation** — Reprise automatique de cette publication après confirmation du conflit.

## Critères de réussite

- **SC-001** Dans le scénario à deux PR, seule la PR encore ouverte et devenue conflictuelle provoque une reprise, sur sa copie existante et sans action manuelle.
- **SC-002** Sur la même PR, le nombre de remises après la correction reste nul tant que la CI du nouveau commit n’a pas réussi. Une fois la remise réussie, le label de routage est retiré.
- **SC-003** Une panne temporaire pendant la réactivation ne lance aucun agent avant que la base et la PR soient prêtes pour la correction.

## Hypothèses et conformité

- Le suivi automatique s’applique aux workflows ayant activé la remise en revue et conservé la copie Meloetta.
- [Symphony](../../SPEC.md) §7.4, §8.1–8.5, §9.5, §11.5 et §17.4 encadrent la réservation, la relance, la copie dédiée, les accès au tracker et les tests.
