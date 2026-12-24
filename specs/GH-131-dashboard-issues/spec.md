# Feature Specification — GH-131 Dashboard des issues
Branche de publication `meloetta/GH-131` · 2026-12-24 · Symphony §13.7, surface locale facultative.

## User Scenarios & Testing
### US1 (P1) Inspecter
L’opérateur filtre les relances, cherche un agent et passe au ticket suivant. Le diagnostic et Git suivent la sélection sans masquer la file sur ordinateur.
### US2 (P1) Intervenir
L’opérateur annule un drain par Échap puis confirme une relance autorisée et reçoit son résultat.
### US3 (P2) Surveiller
L’opérateur déplie Système pour consulter les quotas et retrouve la file après fermeture.
### Edge Cases
File vide, perte de connexion, Git indisponible et changement de sélection pendant une requête doivent rester explicites et sans action involontaire.

## Requirements
### Functional Requirements
- FR-001 Unifier par ticket, dans l’ordre actives, relances, échecs, PR prêtes. Synchroniser indicateurs et filtres, chercher par identifiant, titre, raison ou agent et naviguer avec / et les flèches.
- FR-002 Afficher état, liens, métriques, résumé, activité extensible à 50 étapes et Git en continu, en plein écran jusqu’à 900 px.
- FR-003 Exiger deux clics en trois secondes pour drainer ou relancer, avec progression, annulation et retour accessible. Conserver le rafraîchissement direct.
- FR-004 Conserver contexte, créneaux, connexion, Hub et télémétrie complète repliable. Respecter Pulse Terminal et le mouvement réduit.
### Key Entities
Ticket, tentative, résultat, agent et copie isolée appartiennent au workflow consulté.

## Success Criteria
- SC-001 Chaque ticket apparaît une fois et reste inspectable à 390 × 844 et 1440 × 900.
- SC-002 Aucune action sensible après expiration ou annulation. Les transitions de 110 à 160 ms sans déplacement au survol deviennent imperceptibles en mouvement réduit.

## Assumptions
Les autres résultats restent accessibles sous Toutes. Seules les données disponibles localement sont présentées.
