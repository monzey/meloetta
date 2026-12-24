# Feature Specification — File opérationnelle GH-143

## User Scenarios & Testing

### US1 — Revue en cours (P1)

L’opérateur suit deux PR ouvertes. Quand une PR est fusionnée ou fermée, seule
l’autre reste visible et le compteur passe de deux à un au prochain contrôle.

### US2 — Reprise (P1)

Après redémarrage, une issue passée à Done disparaît même si sa PR est ouverte.
Un échec encore à traiter reste visible avec les mêmes statistiques cumulées.

### Edge Cases

Une réponse absente, ambiguë ou en erreur ne prouve aucune clôture.
Une tentative ou une relance en cours garde la priorité sur un ancien résultat.

## Requirements

### Functional Requirements

- FR-001 Retirer les résultats dont la PR est fermée ou fusionnée à chaque cycle.
- FR-002 Appliquer aussi le retrait aux états terminaux configurés et vérifier les deux conditions à la reprise.
- FR-003 Préserver le travail actif, les échecs à traiter et les revues ouvertes ou incertaines sans interrompre le cycle.
- FR-004 Aligner file, hub et indicateurs sans modifier les cumuls par agent et modèle.

### Key Entities

Le résultat récent appartient à un ticket et peut référencer une PR. Les cumuls
couvrent aussi les tickets sortis de la file.

## Success Criteria

- SC-001 Dès le premier contrôle concluant, zéro résultat clos dans la file et les compteurs, y compris au redémarrage.
- SC-002 Aucun retrait sur erreur seule et aucune variation des cumuls due au filtrage.

## Assumptions

Extension d’observabilité Symphony §§8.5, 13, 14.3 et 17.6. Les règles de
planification et les états terminaux du workflow restent inchangés.
