# Plan GH-68 — Détail des erreurs d’agent

## Contexte technique

Rust, Tokio, Serde et Tracing pour le service, SolidJS pour la vue, Cargo et devenv pour les contrôles. Les adaptateurs sélectionnent un message explicite et le sécurisent via une liste de valeurs effectives liée à la tentative. L’orchestrateur sépare cet extrait de la classification avant d’appliquer sa logique de relance. Un même extrait alimente les journaux, le détail et le signalement permanent. Voir [recherche](research.md), [modèle](data-model.md), [contrat](contracts/diagnostics.md) et [validation](quickstart.md).

## Constitution

- I. Sections Symphony 13.1, 13.7.2 et 15.3 suivies. La conservation en mémoire et la priorité au diagnostic sont documentées.
- II–III. Adaptateurs et orchestration en Rust, tests Cargo dans devenv quand disponible. La vue utilise SolidJS existant.
- IV. Extraction confinée aux adaptateurs et propagation via les interfaces internes. Vérifications locales via doubles.
- V. Les tests couvrent les quatre agents, la protection des secrets avant troncature et la diffusion. Le contrat HTTP GitHub complet tourne dans la CI.
- Revue après conception. Aucune nouvelle dépendance. Les résultats restent associés à la dernière tentative connue.
