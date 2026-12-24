# GH-108 — Actualisation du workflow source

## User Scenarios & Testing

### US1 (P1) — Appliquer une fusion
Après publication sur la branche suivie, l’opérateur voit les prochaines exécutions utiliser les nouvelles instructions, options d’agent et cadence. Une tentative déjà lancée conserve ses fichiers.

### US2 (P1) — Continuer après un refus
Si un projet change de racine en exploitation multi-workflows, l’opérateur reçoit un diagnostic de redémarrage et les deux projets continuent à lancer des tickets.

### Edge Cases
Une source locale sans distant reste éditable. Une panne du distant laisse la relecture locale disponible.

## Requirements

### Functional Requirements
- FR-01 Actualiser le clone contenant le workflow au fil des cycles et appliquer les changements compatibles selon Symphony §6.2.
- FR-02 Préserver toutes les copies de tickets et leurs modifications.
- FR-03 Réutiliser le jeton de publication pour le distant HTTPS privé autorisé sans exposition dans les URL, journaux ou réglages enregistrés.
- FR-04 En instance multiple, refuser et journaliser tout changement de dépôt tracker, workspace.source ou workspace.root avec maintien du workflow actif et des lancements.

### Key Entities
Le clone source fournit le fichier candidat. Chaque projet conserve sa configuration active et ses copies isolées.

## Success Criteria
- SC-01 Après synchronisation réussie, les trois catégories de réglages s’appliquent à la relecture suivante avec zéro redémarrage et zéro copie réinitialisée.
- SC-02 Après refus, deux projets sur deux peuvent encore lancer un ticket.

## Assumptions
Le clone est dédié au service et suit une branche distante accessible. Les changements structurels nécessitent un redémarrage en instance multiple.
