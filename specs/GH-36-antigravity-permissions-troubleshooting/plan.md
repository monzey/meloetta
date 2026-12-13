# Plan — Permissions headless Antigravity et dépannage du tableau de bord (GH-36)

**Branche** : `meloetta/GH-36` | **Date** : 2026-12-13 | **Spécification** : [spec.md](spec.md)

## Résumé

Compléter `README.md` avec un guide opérationnel des permissions headless Antigravity (`~/.gemini/antigravity-cli/settings.json` et `/permissions`), un rappel explicite dans la section de bascule sur quota (`fallback: [antigravity]`) et une courte section de dépannage des quatre statuts fréquents du tableau de bord (`antigravity_permission_denied`, `agent_quota_wait`, `issue_refresh_failed`, `max_failures_reached`). Aucune modification du code Rust ni de l’interface Solid n’est requise.

## Contexte technique

- Documentation Markdown en français dans `README.md`, alignée sur les sources existantes (`src/adapters/publication.rs`, `src/adapters/antigravity.rs`, `src/orchestrator.rs`, `src/dashboard.rs`, `dashboard/src/labels.js`, `package.nix`).
- Aucune nouvelle dépendance.
- Validation locale par vérification du JSON d’exemple, test des expressions régulières `command(regex:...)` sur des cas positifs et négatifs (périmètre et hors périmètre), vérification des ancres Markdown et exécution de la suite Cargo locale prescrite par le workflow.

## Vérification de la constitution

Les cinq principes sont satisfaits avant et après conception :

- **I. Conformité à Symphony** — Le périmètre des règles `permissions.allow` et la posture d’approbation headless sont rattachés à [Symphony §10.5 et §15.5](../../SPEC.md) (moindre privilège, non-blocage sur demande interactive, opérations hors périmètre conservées sous la politique prévue).
- **II. Implémentation en Rust** — Inchangée ; aucune modification de code Rust ni ajout de dépendance.
- **III. Environnement devenv** — Inchangé ; les contrôles Cargo locaux s’appuient sur la chaîne existante.
- **IV. Indépendance des intégrations** — La documentation reste cloisonnée à la configuration propre à Antigravity CLI (`settings.json`, `antigravity.mode`, `/permissions`) sans modifier le cœur d’orchestration.
- **V. Validation des comportements** — Aucun comportement d’exécution n’est modifié. Les exemples (JSON, regex de commande, ancres, libellés et événements de journaux) sont vérifiés automatiquement et confrontés aux sources, puis la suite de tests Cargo locale prescrite est exécutée.

## Phase 0 — Recherche

Les constats vérifiés dans le code source et la documentation officielle d’Antigravity sont consignés dans [research.md](research.md).

## Phase 1 — Conception

- [Objets documentés](data-model.md) : structure de `settings.json`, forme de la commande du pont de publication et table des quatre statuts du tableau de bord.
- [Contrat documentaire](contracts/documentation.md) : exigences exactes de contenu, de périmètre et de renvois dans `README.md`.
- [Guide de validation](quickstart.md) : vérifications JSON, regex (positifs et hors périmètre), ancres Markdown, cohérence code et tests Cargo locaux.

### Fichiers ciblés

| Fichier | Modification prévue |
| --- | --- |
| `README.md` | 1) Sous-section `### Permissions headless Antigravity` dans `## Utiliser Google Antigravity CLI` (exemple `settings.json`, `/permissions`, règle `meloetta agent-tool` quotée, périmètre §10.5/§15.5, `agentMode`/`toolPermission`/`antigravity.mode`, sandbox Linux, `deny > ask > allow`, diagnostic exit `0`, note sous-commandes/wrappers/préfixes). 2) Rappel et lien dans `## Reprendre un ticket après épuisement d’un quota` pour `fallback: [antigravity]`. 3) Lien discret depuis `## Passer un ticket en revue`. 4) Sous-section `### Dépannage des statuts courants` dans `## Consulter le tableau de bord local`. |
