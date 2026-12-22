# Proposition de mise à jour de Meloetta dans Bonsly

GH-109 · 2026-12-22 · Hors orchestration, aucune exigence Symphony modifiée.

## User Scenarios & Testing

### US1 — Publier une version (P1)

Le responsable pousse v1.2.3. Si Bonsly référence v1.2.2, il reçoit une
proposition vers master avec la nouvelle version et sa révision résolue.
La CI et la décision de fusion restent sous son contrôle.

### US2 — Relancer une proposition (P2)

Depuis Actions, le responsable indique un tag existant ou sélectionne ce
tag comme référence. Une seconde exécution retrouve la même proposition.

### Edge Cases

Ignorer les suppressions. Refuser une référence invalide, une cible ambiguë,
un accès refusé ou une modification collatérale avant publication.
Si master est déjà à jour, aucune nouvelle proposition.

## Requirements

### Functional Requirements

- FR-001 Chaque publication v* doit proposer la version correspondante dans Bonsly.
- FR-002 Seules la référence de Meloetta et sa résolution peuvent changer. Préserver notamment bonsly-private et exclure toute fusion automatique.
- FR-003 Permettre une reprise manuelle avec tag facultatif sans doublon.
- FR-004 Documenter les droits dédiés et fixer les versions des actions de publication.

### Key Entities

Un tag désigne une révision. La proposition associe cette version à la configuration de Bonsly.

## Success Criteria

- SC-001 Pour une nouvelle version, une seule PR ouverte par tag après deux exécutions, limitée aux deux fichiers de version.
- SC-002 Zéro publication sur les erreurs décrites et zéro changement des autres dépendances.

## Assumptions

Sans saisie, la référence sélectionnée doit être un tag v*. Le responsable fournit les accès aux deux dépôts. Le déploiement après fusion reste externe.
