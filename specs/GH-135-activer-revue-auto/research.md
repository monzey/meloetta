# Research: Activer la boucle de revue automatique

## Activer le bloc existant plutôt qu’un nouveau mécanisme

- **Decision**: Renseigner `github_publish.review.automatic` dans `WORKFLOW.md` et ajuster le prompt. Ne pas modifier l’orchestrateur ni l’adaptateur GitHub.
- **Rationale**: GH-114 et `docs/github-publish.md` définissent déjà l’agent, les consignes, `max_rounds`, le signal `automatic_review_pending` et la transmission des observations. Le ticket demande d’activer cette fonctionnalité.
- **Alternatives considered**: Exposer une variable Liquid `automatic_review` pour conditionner le prompt. Rejeté : une variable inconnue casse le rendu (§5.4, §12.2), et ajouter la variable serait un changement moteur hors périmètre. Le workflow du dépôt active le bloc, donc le texte peut être inconditionnel à l’intérieur des sections déjà gardées par `review_label` ou `review_status`.

## Agent, borne et consignes

- **Decision**: `agent: codex`, `max_rounds: 3`, consignes en bloc YAML couvrant le diff, les artefacts Spec Kit, `AGENTS.md` / `SPEC.md` / constitution, les secrets, les tests, `docs/` plutôt que `README.md`, et le triplet fichier / risque / exemple.
- **Rationale**: Le ticket fixe ces valeurs. `codex` est `agent.kind` et possède les outils de publication. `grok` reste le repli développeur, pas le relecteur. La validation existante refuse un agent hors préférence, une consigne vide et une borne nulle.
- **Alternatives considered**: Relecteur `grok`. Rejeté par le ticket. Borne 1. Rejeté : le ticket demande 3, ce qui laisse une revue initiale et des relances.

## Test de caractérisation du fichier réel

- **Decision**: Étendre `tests/workflow.rs` pour parser `WORKFLOW.md`, vérifier le bloc et chercher les deux phrases du prompt rendu.
- **Rationale**: La constitution exige un test pour un comportement observable. `cargo test --locked --test workflow` est le critère d’acceptation. Les tests existants parsent déjà ce fichier ; ils ne verrouillent pas encore la politique.
- **Alternatives considered**: Vérification manuelle seule. Rejetée par la constitution et par le critère de parse du ticket.
