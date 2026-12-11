# Spécification — Activité Antigravity en direct

**Ticket** GH-49 | **Date** 2026-12-11 | **Statut** Spécifiée

## Scénarios et tests

### US1 — Lire les réponses au fil du tour (P1)

L’opérateur lit un aperçu de la réponse Antigravity pendant sa rédaction et retrouve
le message assemblé dans la timeline à la fin de l’étape.

**Test indépendant** — Simuler des réponses entrelacées, plusieurs fragments par
réponse et une réponse complète en un seul événement.

1. Pendant la rédaction, le compte rendu avance à mesure que le texte devient
   affichable. La timeline conserve ses entrées précédentes.
2. À la fin de chaque réponse, la timeline reçoit un seul message et le compte
   rendu est actualisé avant le résultat final.
3. Quand le résultat final fournit un texte, ce texte devient le compte rendu
   du tour. Les anciens formats de réponse restent acceptés.

### US2 — Identifier les outils et délégations (P2)

L’opérateur identifie les commandes, les fichiers et les délégations, y compris si
l’agent annonce un outil avant d’en fournir les détails.

**Test indépendant** — Simuler un nom d’outil isolé, des paramètres d’outil et une
délégation contenant des métadonnées privées.

1. Les étapes portent une catégorie et un libellé utiles avec ou sans paramètres.
2. La délégation affiche le type ou le rôle de ses sous-agents. Les métadonnées
   privées et sorties d’outils restent internes.
3. Les étapes d’entrée utilisateur et de point de reprise laissent la timeline
   intacte.

### US3 — Comprendre les différences de réflexion (P3)

L’opérateur sait que le détail de réflexion dépend du flux produit par l’agent.

**Test indépendant** — Simuler un compteur de réflexion seul puis une étape
explicite de réflexion.

1. Un compteur seul ne crée aucune entrée Réflexion.
2. Une étape explicite reste reconnue. La documentation explique la différence
   entre Codex et Antigravity en mode headless.

### Cas limites

- Des réponses simultanées restent distinctes. Les limites de mémoire s’appliquent
  même si une réponse ne se termine jamais ou comporte un grand nombre de fragments.
- Un fragment pouvant contenir le début d’un secret attend la fin de son mot avant
  d’alimenter l’aperçu. Les textes très longs restent bornés et lisibles en UTF-8.
- Un résultat final sans texte laisse disponible le dernier compte rendu exploitable.

## Exigences

- **FR-001** — Assembler les fragments en ordre d’arrivée pour chaque réponse, dans
  un espace borné. Mettre à jour le compte rendu pendant la réponse sans ajouter
  d’étape par fragment. Publier un message assaini à sa clôture.
- **FR-002** — Actualiser le compte rendu avec la réponse du résultat final et
  conserver les formats d’activité et replis historiques.
- **FR-003** — Classer l’activité outil à partir des informations disponibles et
  résumer les délégations par le type ou le rôle des sous-agents.
- **FR-004** — Assainir les résumés, masquer les secrets reconnus par les règles
  existantes, présenter les chemins de fichiers sans préfixe absolu, et exclure
  les sorties d’outils, métadonnées privées de délégation et charges utiles brutes.
- **FR-005** — Écarter l’entrée utilisateur et les points de reprise des étapes
  visibles.
- **FR-006** — Reconnaître la réflexion explicite, laisser les compteurs seuls
  sans étape de réflexion et documenter la différence entre les agents.

### Entités

- Réponse en cours, identifiée par son index d’étape et composée de fragments.
- Étape normalisée, visible dans la timeline et associée à un statut.
- Dernier compte rendu, visible dans le détail du ticket.

## Critères de réussite

- **SC-001** — Pour une réponse de plus de 50 fragments, la timeline reçoit
  exactement un message à la clôture. Le compte rendu évolue avant la clôture,
  à la clôture puis à la réception du résultat final.
- **SC-002** — Les jeux d’essai couvrent Commande, Fichier et Outil ainsi qu’une
  délégation, avec zéro sortie brute, URI privée ou secret de test rendu visible.
- **SC-003** — Les jeux d’essai couvrent les étapes techniques et le compteur de
  réflexion sans entrée parasite, ainsi que l’étape de réflexion explicite.

## Hypothèses et périmètre

Le tableau de bord utilise les événements normalisés de GH-40. Les conventions
natives du mode headless suivent le [protocole documenté par Google][agy].
La fonctionnalité couvre la représentation de l’activité et la validation
associée dans Symphony (§§ 13.1, 13.4, 13.7 et 17.6 de [SPEC.md](../../SPEC.md)).
Les compteurs et signaux d’inactivité servent au suivi existant de l’exécution.

[agy]: https://antigravity.google/docs/cli/headless/
