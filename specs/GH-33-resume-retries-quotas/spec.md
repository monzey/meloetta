# Spécification — Reprendre les relances et délais de quota après redémarrage

**Branche** — `meloetta/GH-33` · **Date** — 2026-12-11 · **Ticket** — GH-33

Cette évolution prolonge GH-28 et couvre [Symphony](../../SPEC.md) §§ 4.1.5–4.1.8, 7.4, 8.2–8.6, 9.2, 10.1–10.4, 13 et 17. Elle met en œuvre l’extension de persistance des relances et du contexte de session de [Symphony §18.2](https://github.com/openai/symphony/blob/main/SPEC.md#182-recommended-extensions-not-required-for-conformance).

## Scénarios utilisateur et tests

### US1 — Retrouver les échéances (P1)

L’opérateur redémarre Meloetta alors que des tickets attendent une relance ou qu’un agent est suspendu pour quota.

**Test indépendant** — Redémarrer avec une relance future, une relance échue et un quota futur. La première attend, la deuxième redevient éligible sans doublon et l’agent suspendu est indisponible dès le premier lancement.

### US2 — Réconcilier la reprise avec le routage courant (P1)

L’opérateur ferme ou retire un ticket du routage, ou change le périmètre du workflow pendant l’arrêt.

**Test indépendant** — Au redémarrage, nettoyer la copie d’un ticket terminal, conserver celle d’un ticket retiré et ignorer la relance de l’ancien périmètre, y compris si un ticket actuel porte le même identifiant.

### US3 — Poursuivre le travail ou la publication (P1)

L’opérateur redémarre pendant une tentative ou une attente de CI. Meloetta reprend le travail dans la copie existante selon les règles de l’adaptateur.

**Test indépendant** — Interrompre une tentative après modification de la copie et redémarrer. Vérifier la réutilisation de la copie et le lancement d’une seule nouvelle tentative. Redémarrer séparément avec un suivi CI et vérifier que celui-ci reprend pour la même PR et le même commit.

### Cas limites

- Si le suivi des tickets est momentanément indisponible, la relance attend une validation réussie.
- Un ticket bloqué par une dépendance pendant l’arrêt suit les règles d’éligibilité courantes. Sa copie reste disponible si la dépendance est levée.
- Un enregistrement incomplet est signalé, tandis que les enregistrements exploitables restent récupérables.
- Un processus de l’ancienne exécution ne compte jamais comme actif au démarrage. Toute reprise effective passe par l’adaptateur.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Conserver l’identité du ticket, le périmètre, le numéro de tentative, l’échéance, le motif et les éléments de reprise de la copie ou de la publication.
- **FR-002** — Restaurer les échéances de quota par agent avant le premier lancement. Un agent suspendu reste indisponible jusqu’à son échéance.
- **FR-003** — Vérifier l’identité, l’état, le routage et le périmètre actuels avant de réarmer une relance. Appliquer les règles existantes de réconciliation pour les tickets absents, retirés, terminaux ou hors périmètre.
- **FR-004** — Respecter les échéances futures et appliquer la planification, les limites de concurrence et la déduplication normales aux échéances dépassées.
- **FR-005** — Reprendre une tentative interrompue dans sa copie existante via l’adaptateur et reprendre un suivi de revue pour la publication correspondante si sa configuration s’applique toujours.
- **FR-006** — Continuer lorsque des données manquent ou sont inutilisables, et rendre les restaurations, les données ignorées et les erreurs compréhensibles dans les diagnostics.

### Entités principales

- **Relance** — Identité et périmètre du ticket, tentative, délai, motif et contexte de reprise.
- **Suspension de quota** — Agent et échéance.
- **Tentative interrompue** — Copie et étape à reprendre, agent précédent et contexte de revue éventuel.

## Critères de réussite

- **SC-001** — Zéro lancement avant une échéance future, puis un lancement admissible pour une seule relance échue dans le scénario de test.
- **SC-002** — Zéro lancement par l’agent suspendu avant son échéance, y compris lors du premier cycle suivant le redémarrage.
- **SC-003** — Zéro lancement pour un ticket devenu terminal ou non routable, et zéro réutilisation d’une relance de l’ancien périmètre.
- **SC-004** — La reprise conserve les modifications de la copie ou suit le couple PR et commit déjà enregistré. Les données valides restent récupérables en présence d’une entrée incomplète.

## Hypothèses

Un seul orchestrateur pilote un workflow et sa copie d’état. La récupération utilise le même emplacement de stockage et une copie de travail compatible avec le workflow courant. Git et le suivi de tickets restent les références pour la copie, le routage et l’état de publication.
