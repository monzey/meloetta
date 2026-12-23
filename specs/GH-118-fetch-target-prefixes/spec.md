# Cibles créées en cours de ticket

Symphony §§3.2, 9.3, 10.5 et 15.5 laissent au dépôt la convention et à l’hôte le contrôle des lectures.

## User Scenarios & Testing
### US1 (P1) Préparer et publier
Après création de la copie sur main, créer feat-dashboard puis la demander et publier vers elle. Vérifier que feat-autre reste absente.
### US2 (P1) Reprendre
Après déplacement de la cible, reprendre la même PR et préparer une fusion en conservant les modifications locales.
### Edge Cases
Refuser une cible supprimée, invalide ou interdite, un changement de cible et une source protégée.

## Requirements
### Functional Requirements
- FR-001 Accepter noms exacts et préfixes explicites terminés par une étoile dans les deux listes, conserver les sources historiques et protéger les cibles.
- FR-002 Lire uniquement la branche demandée avec les accès hôte, à la demande et avant publication. Garder la base initiale distincte.
- FR-003 Conserver cible et PR pour registre, CI, revue et conflits. Documenter règles et erreurs pour chaque profil.
### Key Entities
Une règle autorise des branches. Une publication lie le ticket à deux noms concrets et une PR.

## Success Criteria
- SC-001 Une cible tardive disponible en une demande, zéro push ou PR en cas de refus.
- SC-002 Une seule PR après reprise, aucune modification locale perdue.

## Assumptions
Dépôt de publication configuré et registre hôte persistant. Le suffixe du préfixe doit être non vide.
