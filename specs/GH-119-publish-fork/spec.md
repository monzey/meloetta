# Publication depuis un fork — GH-119

Symphony §§10.5, 11.5 et 15.3–15.5 encadrent les opérations de l’hôte et la protection des accès.

## User Scenarios & Testing
### User Story 1 - Publier (P1)
Un contributeur configure son fork. En publiant deux fois le même commit il obtient une seule PR dans la cible et seule la branche du fork reçoit le commit.
### User Story 2 - Reprendre (P1)
Un opérateur déclare une PR existante. Après redémarrage il retrouve le même numéro et le même commit. Un changement de dépôt ou un SHA erroné entraîne un refus.
### User Story 3 - Réviser (P2)
Après revue ou conflit, le contributeur intègre la base cible et republie sur le fork. La revue automatique et la CI suivent la nouvelle révision dans la cible.
### Edge Cases
Un réseau inconnu ou différent bloque la publication. Une CI sans exécution doit signaler les vérifications manuelles possibles.

## Requirements
### Functional Requirements
- FR-001 Limiter les écritures Git à la tête configurée du même réseau et conserver la cible pour la base et la PR. Permettre deux accès distincts réservés à l’hôte.
- FR-002 Contrôler ticket, dépôts, branches, numéro et commit à la déclaration et à la reprise. Préserver les associations historiques mono-dépôt.
- FR-003 Contrôler ces identités en revue et suivre les conflits et la CI de la révision courante sans étendre les droits.
### Key Entities
Une publication relie un ticket à une PR cible et à une révision source.

## Success Criteria
### Measurable Outcomes
- SC-001 Deux publications successives donnent une PR et zéro push dans la cible distincte.
- SC-002 Aucune déclaration hors périmètre acceptée. Une association historique reste exploitable.
- SC-003 Aucune remise pour un autre SHA ou une CI requise absente.
## Assumptions
La tête omise désigne la cible. L’opérateur fournit les autorisations et gère les approbations Actions.
