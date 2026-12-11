# Plan GH-65 — Lisibilité du tableau de bord

**Copie** — GH-65  
**Spécification** — [spec.md](spec.md)

## Résumé

Mettre en forme les valeurs dans le navigateur, hiérarchiser les cartes et le détail, puis dessiner les proportions d’usage et de changements Git en CSS.

## Contexte technique

JavaScript, SolidJS, Vite et CSS natif dans `dashboard/`, sans nouvelle dépendance. Utiliser l’horloge de l’application et les données de l’instantané, du flux SSE et du détail existants. Garder les tests Node et le rendu Solid en mémoire. Pour Cargo, utiliser la sélection sans `github_contract` documentée dans le [guide](quickstart.md).

## Vérification de la constitution

Les choix de présentation de Symphony §13.4 sont documentés dans [research.md](research.md). La projection Rust, les intégrations, l’environnement devenv et les interfaces existantes restent dans leur périmètre actuel. Les comportements observables sont couverts par des tests de formatage ou de rendu. Ces conditions restent satisfaites après la conception des données et de l’interface.

## Structure et phases

- Phase 0 — préciser les formats, dénominateurs et états dans [research.md](research.md).
- Phase 1 — décrire les [données](data-model.md), le [contrat de présentation](contracts/dashboard.md) et le [guide de validation](quickstart.md).
- Implémentation — centraliser les formats dans `dashboard/src/format.js`. Partager les badges, horodatages et blocs de ticket dans `dashboard/src/TicketStatus.jsx`, avec les libellés existants de `labels.js`. Adapter `App.jsx`, `Metrics.jsx`, `TicketDetail.jsx` et `style.css`, avec les tests de `dashboard/src/`.
