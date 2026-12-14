# Spécification — Charger plusieurs workflows avec leurs trackers configurés

**Branche** `meloetta/GH-106`

**Date** 2026-12-14

**Ticket** GH-106

**Périmètre Symphony** [§2.1, §4.2, §5.1, §6.2, §8.3–8.6 et §17.4](../../SPEC.md)

## Scénarios et tests

### US1 — Sélectionner les tickets de chaque projet (P1)

L’opérateur lance Meloetta avec les workflows de Rotom et de Bonsly pour utiliser
leurs instructions, leurs copies, leurs hooks et leurs destinations de publication.

1. Si les deux workflows surveillent Arceus, le label `repo:rotom` route le ticket
   vers Rotom et le label `repo:bonsly` vers Bonsly.
2. Si les workflows surveillent deux dépôts distincts, chacun traite son ticket
   même quand les deux tickets ont le même numéro.
3. Avec un seul workflow, les trois formes de lancement historiques fonctionnent.

### US2 — Résoudre un routage ambigu (P1)

L’opérateur repère et corrige une issue qui satisfait les règles de deux workflows
du même tracker.

1. Une issue portant les deux labels attend et les journaux nomment son tracker
   et les workflows en concurrence. Retirer un label permet le départ du seul
   workflow correspondant.
2. Si un ticket actif devient ambigu, la prochaine réconciliation suspend la
   tentative. Une reprise conserve son association tant que son workflow demeure
   éligible. Si ses règles cessent de correspondre, sa tentative est retirée.

### US3 — Respecter un plafond commun et reprendre une tentative (P1)

L’opérateur partage des ressources entre workflows et redémarre Meloetta pendant
une tentative ou un délai de reprise.

1. Avec un plafond de un, deux tickets de deux workflows ne lancent jamais deux
   agents simultanément, y compris si l’un attend une relance.
2. Au redémarrage, la tentative retrouve son workflow, son dossier et son contexte
   de revue. Un autre workflow ne peut pas prendre le même ticket pendant cette
   reprise.

### Cas limites

- Deux références au même workflow ou des racines de copies qui se recouvrent
  provoquent une erreur de démarrage.
- Une relecture invalide garde les dernières règles valides pour la détection
  des ambiguïtés et suspend les nouveaux départs du workflow concerné.
- Une interruption de lecture d’un tracker laisse les autres trackers avancer.

## Exigences

- **FR-001** — Charger plusieurs chemins explicites et conserver le comportement
  du lancement à un fichier.
- **FR-002** — Lire chaque tracker selon sa configuration et utiliser le clone,
  les hooks, les instructions, les paramètres d’agent et la publication du
  workflow sélectionné.
- **FR-003** — Détecter et signaler les correspondances multiples selon le
  tracker, l’état actif et les labels requis avant tout départ ou reprise.
- **FR-004** — Identifier les tickets par leur tracker et leur identité stable et
  réserver une tentative à la fois, y compris pendant une relance.
- **FR-005** — Restaurer les tentatives dans le workflow et la copie enregistrés.
- **FR-006** — Appliquer le plafond d’agents à l’instance entière, en plus des
  limites définies par chaque workflow.
- **FR-007** — Donner à l’opérateur un accès HTTP distinct aux tickets homonymes
  quand il active le tableau de bord, et documenter le lancement, les limites,
  les trackers partagés et distincts, les ambiguïtés et la reprise.

### Entités principales

- **Workflow** — Fichier qui définit le projet, son tracker et ses règles.
- **Ticket** — Identité stable dans un tracker, avec un numéro lisible.
- **Tentative** — Réservation du ticket par un workflow, active ou en attente de reprise.

## Critères de réussite

- **SC-001** — Deux tickets partageant un tracker arrivent chacun dans le bon
  clone avec ses instructions, ses hooks et sa destination.
- **SC-002** — Deux dépôts fournissant chacun un ticket du même numéro produisent
  deux tentatives distinctes.
- **SC-003** — Une correspondance double produit zéro départ tant que l’ambiguïté
  persiste, puis un seul départ après correction.
- **SC-004** — Avec une limite globale de un, au plus un agent s’exécute. Après
  interruption, la relance conserve le workflow et la copie de la tentative.
- **SC-005** — Chaque forme historique de lancement sélectionne le même fichier
  qu’auparavant.

## Hypothèses

Le choix des fichiers, le plafond commun et l’identité des copies et trackers
sont des paramètres de démarrage en mode multi-workflows. Chaque workflow
recharge ses règles de routage et ses instructions. Les dépendances d’une issue
peuvent empêcher son exécution après sélection. Une configuration de routage
par labels distincts permet de partager un dépôt.
