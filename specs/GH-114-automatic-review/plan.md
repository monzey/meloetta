# GH-114 — Plan de revue
## Résumé
Étendre la reprise CI existante avec une vérification sans écriture puis une tentative indépendante. Réserver la remise au suivi après accord.
## Contexte technique
Rust, Tokio, serde, Cargo et profil devenv existants. Aucune dépendance supplémentaire.
## Constitution avant et après conception
I–V respectés par les interfaces Agent et SessionEvent, le scheduler unique, la reprise fichier et les tests Cargo avec doubles. Les opérations GitHub restent dans leur adaptateur.
## Structure
Phase 0 — recherche dans src/orchestrator.rs et src/adapters/github/publish.
Phase 1 — contrat du workflow et modèle durable dans src/orchestrator/recovery.rs.
Phase 2 — transitions et tests dans tests/orchestration.rs, documentation dans README.md.
