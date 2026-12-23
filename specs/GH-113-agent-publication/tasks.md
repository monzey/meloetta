# Tâches GH-113
## Préparation et fondations
- [X] T001 Vérifier les contrats dans src/adapters/github/publish/tests.rs et ajouter les cas de branches et de reprise.
- [X] T002 Configurer le périmètre et le registre dans src/workflow.rs et src/main.rs.
## US1 — publier les trois parcours
- [X] T003 [US1] Séparer les références de copie et contrôler source et cible dans src/adapters/github/publish.rs.
## US2 — déclarer sans pousser
- [X] T004 [US2] Vérifier numéro, ticket et commit dans src/adapters/github/publish.rs.
## US3 — reprendre la même PR
- [X] T005 [US3] Résoudre le registre et les anciennes PR dans src/adapters/github/publish/review.rs pour suivi et conflits.
## Validation
- [X] T006 Documenter la migration dans README.md et adapter WORKFLOW.md. Exécuter les tests Cargo autorisés.

Ordre séquentiel sur le même adaptateur, US1 constitue le premier incrément. Les exemples de chaque parcours peuvent être rédigés en parallèle des tests.
