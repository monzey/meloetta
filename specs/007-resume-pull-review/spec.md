# Spécification — Reprendre une revue de PR (GH-15)

**Copie de travail** de GH-15
**Créée le** 2026-12-09
**Entrée** GH-15, suite de GH-12 et GH-14

## Scénarios et tests

### US1 — Confier les changements à une personne qui révise (P1)

La personne qui révise peut prendre en charge la PR après validation de la version publiée. Le créneau redevient disponible pour un autre ticket.

1. Après confirmation des vérifications du SHA publié, une remise rend la PR prête pour la revue et retire le label de routage. Le ticket et la PR restent ouverts et la copie est conservée.
2. Si le retrait échoue, Codex reçoit l’étape bloquée. En rejouant la remise du même SHA, il obtient le même lien de PR et le retrait est confirmé.
3. Une lecture du ticket au moment du retrait préserve la copie et l’unicité de l’exécution.

**Test indépendant** — Publier un SHA sur une PR brouillon, simuler la CI et le retrait du label, puis constater la libération du créneau et la conservation de la copie.

### US2 — Relancer une révision sur la même PR (P2)

La personne qui révise formule ses retours dans la PR puis remet le label. Codex lit les retours, modifie le code, relance les contrôles du workflow et remet les changements en revue.

1. Jusqu’au retour du label, le ticket en attente reste inéligible, y compris au redémarrage. Après son retour, le cycle de lecture reprend la même copie.
2. Les retours incluent les liens de revue et les fils en ligne non résolus avec leur emplacement.
3. Une révision conserve le numéro de PR et la branche de tête. Une PR fermée, fusionnée ou hors périmètre produit un signal explicite et aucune seconde PR.

**Test indépendant** — Avec une PR et une copie déjà existantes, retirer puis remettre le label autour d’un redémarrage, lire les retours et publier un nouveau SHA sur la seule PR.

### Cas limites

- Une CI en attente, en échec ou associée à un autre SHA ne permet pas la remise.
- Une réponse perdue après le retrait peut être reprise par vérification de l’état GitHub.
- Un fil déplacé par un changement expose son emplacement original si la position actuelle manque.

## Exigences

- **FR-001** Le workflow définit le label de reprise et les conditions du passage en revue. Le choix du label fait partie du routage existant.
- **FR-002** La remise vérifie la PR ouverte et les contrôles requis du SHA publié avant de retirer le label choisi. Ce retrait est vérifiable et rejouable.
- **FR-003** La remise libère le créneau sans blocage en mémoire ni suppression de la copie. La réconciliation pendant la remise ne lance aucune exécution concurrente.
- **FR-004** L’issue reste ouverte. Le retour du label permet la reprise normale après remise ou redémarrage.
- **FR-005** La lecture des retours valide le dépôt, la branche du ticket, la base et la PR ouverte. Elle fournit les demandes de revue, commentaires et fils en ligne non résolus avec liens et emplacement.
- **FR-006** La révision réutilise la même PR. Une PR fermée, fusionnée ou hors périmètre est signalée avant de publier.
- **FR-007** Les opérations GitHub sont bornées au ticket, exécutées côté hôte et utilisent un accès distinct de la lecture des Issues. Le cœur continue de décider de l’éligibilité et du cycle de vie.

### Entités

- **Ticket et copie** — Identité, label de routage, branche de tête et dossier conservé.
- **PR** — Numéro, dépôt, base, tête, SHA, état et lien.
- **Retour de revue** — Corps et lien, état de la revue ou emplacement du fil et état de résolution.

## Critères de réussite

- **SC-001** Un cycle comprenant deux remises publie deux SHA successifs dans une seule PR, sur une seule branche et dans la même copie.
- **SC-002** Pendant une remise puis pendant l’absence du label, aucune seconde exécution du ticket ne démarre. Le premier cycle éligible après relabel et redémarrage peut reprendre le ticket.
- **SC-003** Un échec injecté au retrait est indiqué. Le rejeu confirme le retrait sans recréer la PR ni pousser une seconde fois.
- **SC-004** Les scénarios de PR fermée, fusionnée et hors périmètre déclenchent zéro nouvelle publication et ne livrent aucun retour hors périmètre.

## Hypothèses et conformité

- Les changements continuent d’être relus sur la PR d’origine. La remise rend la PR brouillon prête pour revue une fois les contrôles confirmés.
- Le mécanisme est activé dans le workflow du projet. Les workflows utilisant seulement la publication conservent leur contrat.
- [Symphony](../../SPEC.md) §8.2–8.5 s’applique à l’éligibilité et à la réconciliation. §9 s’applique à la conservation des copies, §11.5 à la séparation des accès et §12 à la politique exprimée dans le workflow.
