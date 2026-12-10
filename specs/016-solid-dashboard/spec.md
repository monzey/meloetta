# Spécification — Migration du tableau de bord

**Ticket** GH-38 · **Date** 2026-12-10

## Scénarios utilisateur et tests

### US1 — Suivre l’activité en direct (P1)

L’opérateur consulte les compteurs globaux et par agent, les tentatives actives (avec leur durée et compteurs de tokens) et les relances pour savoir ce qui est en cours et quand le prochain contrôle aura lieu.

**Test indépendant** — Fournir un instantané initial, interrompre le flux puis transmettre un nouvel instantané après reconnexion.

1. À l’ouverture, la page indique le chargement, puis affiche l’instantané initial. Elle passe à « En direct » au premier événement d’état.
2. En cas de coupure, la page signale la reconnexion, conserve le dernier instantané et se resynchronise à l’événement suivant.
3. Chaque seconde, les échéances se rapprochent et les durées globale, par agent et des tentatives actives progressent lorsqu’une tentative est active et que le flux est en direct.

### US2 — Examiner un ticket et sa publication (P2)

L’opérateur consulte les derniers résultats, ouvre les tickets et PR associés et vérifie le commit ou l’état de la CI.

**Test indépendant** — Fournir des résultats avec et sans publication, puis ouvrir et fermer le détail du commit au clavier.

1. Les cartes présentent les motifs, transitions d’agent, dates, résultats et informations de CI disponibles.
2. Le détail du commit est fermé initialement. Il s’ouvre et se ferme au clavier, et reste ouvert si le même ticket reçoit une mise à jour.

### US3 — Utiliser le tableau de bord distribué (P3)

L’opérateur ouvre le tableau de bord local fourni dans le binaire et accède à ses données depuis la même origine.

**Test indépendant** — Construire le frontend et le binaire, puis vérifier les réponses de la page, des ressources statiques et de l’API.

1. La page et ses ressources intégrées se chargent avec les types attendus et les routes de données existantes restent disponibles.
2. La chaîne de vérification du dépôt construit l’application à partir des dépendances verrouillées et peut exécuter les tests existants.

### Cas limites

- Si l’instantané initial est indisponible, la page signale la reconnexion et accepte le prochain état reçu.
- Les listes vides conservent leurs messages dédiés. Les liens optionnels et le détail du commit n’apparaissent que lorsque la donnée associée est disponible.
- La durée se base sur les totaux publiés lorsque le flux est interrompu ou qu’aucune tentative n’est active. Une tentative sans compteur de tokens indique qu’aucun compteur n’a été reçu, et les compteurs partiels affichent `—` pour les valeurs absentes. Le compte à rebours reste borné à zéro.

## Exigences

- **FR-001** — Conserver l’initialisation par l’instantané HTTP, les trois états de connexion et la resynchronisation par flux d’événements.
- **FR-002** — Afficher les compteurs globaux (`agent_totals`), la ventilation par agent (`metrics_by_agent`), les durées et compteurs par tentative active ainsi que les trois listes existantes, avec une actualisation des durées et échéances chaque seconde selon les règles actuelles.
- **FR-003** — Conserver l’affichage des liens, badges CI, motifs, résultats, bascules d’agent et échéances de quota, ainsi que l’état du détail du commit pour un même ticket.
- **FR-004** — Préserver la présentation et la navigation accessible, dont les régions nommées, le statut annoncé et l’ouverture du détail au clavier.
- **FR-005** — Préserver les réponses HTTP et le format des événements sur les routes existantes, ainsi que l’intégration des ressources dans le binaire.
- **FR-006** — Remplacer la pile frontend selon GH-38 et conserver les commandes de test et de construction, avec une résolution reproductible depuis le verrou de dépendances.

### Entités principales

- Instantané d’activité avec compteurs, totaux globaux et par agent, et listes de tentatives (avec durée et tokens éventuels), relances et résultats.
- Ticket identifié de façon stable, avec dernier événement et éventuelles données de publication, de CI et de quota.

### Exigences Symphony

[Sections 13.7 à 13.7.2](../../SPEC.md#137-optional-http-server-extension) relatives à l’observation sur la même origine. Le tableau de bord conserve son rôle d’observation locale.

## Critères de réussite

- **SC-001** — Le scénario nominal et la reconnexion présentent les trois états attendus. Deux lectures espacées d’une seconde montrent l’évolution des durées applicables.
- **SC-002** — Les trois listes et leurs états vides sont consultables, les régions sont nommées et le détail du commit peut être manipulé intégralement au clavier.
- **SC-003** — La page et ses deux types de ressources sont servis par le binaire. Les suites frontend et Rust et la construction Nix réussissent avec le verrou versionné.

## Hypothèses

- Les instantanés sont complets et le contrat du tableau de bord existant sert de référence.
- Le serveur local, la logique d’orchestration et les règles de publication restent hors du périmètre de la migration.
