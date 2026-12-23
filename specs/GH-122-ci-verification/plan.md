# Plan — Pipeline de tests et de vérification

**Ticket** : GH-122 · **Spécification** : [spec.md](spec.md) · **Date** : 2026-12-23

## Résumé

Ajouter au workflow `nix.yml` le formatage Rust, Clippy en avertissements fatals, le lint Biome du tableau de bord et les audits `cargo deny` et `npm audit`, avec une justification obligatoire pour chaque exception. Faire tester et compiler le tableau de bord avant `cargo test` dans `release.yml`, faire échouer le test d’embarquement si les fichiers sont absents, lancer `npm test` dans la vérification Nix et exposer ce paquet dans `checks`. Ajouter un smoke Playwright contre le binaire réel et aligner `WORKFLOW.md` sur les cibles sans socket.

## Contexte technique

**Langage** : Rust (édition 2024, toolchain stable) et JavaScript (Node 22, SolidJS, Vite).

**Dépendances ajoutées** : `@biomejs/biome` dans `dashboard` ; `@playwright/test` dans `dashboard/e2e`, hors du graphe npm consommé par `package.nix`. `cargo-deny` est installé dans la CI, pas dans le binaire.

**Stockage** : fichiers de configuration (`deny.toml`, exceptions d’audit npm, reprise JSON du smoke).

**Tests** : contrat `tests/release_contract.rs` et nouveau contrat `tests/ci_contract.rs` sans socket ; `npm --prefix dashboard test` ; smoke `npm --prefix dashboard/e2e test`. La suite Cargo locale reste la sélection sans `github_contract` ni `ntfy_http_contract`. `nix build` n’est pas lancé dans cette copie parce que la vérification du paquet exécute ces cibles à socket.

**Plateforme** : Ubuntu 24.04 en CI, Linux pour Nix (`x86_64-linux`, `aarch64-linux`).

**Contraintes** : ne pas ouvrir de socket pour vérifier l’interdiction ; ne pas lancer `cargo test --locked` sans sélection de cibles. Le timeout du job de lint et du job navigateur est relevé. Le job `test` existant conserve la suite complète.

**Échelle** : un dépôt, deux workflows GitHub Actions, un flake.

## Contrôle de la constitution

- **I. Symphony** : hors orchestration. Les § 3.3 et § 15 restent inchangés. Aucune règle d’éligibilité n’est modifiée.
- **II. Rust** : Cargo reste l’outil de compilation et de test du service. Les ajouts Node sont limités au tableau de bord et à la CI.
- **III. devenv** : la validation locale utilise devenv lorsqu’il est disponible. Aucune nouvelle dépendance n’est exigée dans `devenv.nix` : Node 22 y est déjà fourni, Playwright et cargo-deny restent des outils de CI.
- **IV. Indépendance des intégrations** : aucun adaptateur n’est modifié hors corrections de formatage et d’avertissements Clippy.
- **V. Validation** : le contrat de publication, le contrat de CI et le smoke navigateur couvrent les comportements observables.

Gate avant recherche : pass. Aucune violation.

## Structure

```text
specs/GH-122-ci-verification/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/ci-pipeline.md
└── tasks.md
.github/workflows/nix.yml
.github/workflows/release.yml
package.nix
flake.nix
deny.toml
dashboard/package.json
dashboard/biome.json
dashboard/scripts/audit.mjs
dashboard/audit-exceptions.json
dashboard/e2e/
src/dashboard.rs
src/adapters/codex.rs
src/adapters/github/publish/tests.rs
tests/release_contract.rs
tests/ci_contract.rs
WORKFLOW.md
```

## Conception

- [Recherche](research.md) — Biome, cargo-deny, ordre de publication, smoke.
- [Modèle](data-model.md) — contrôles, exceptions, cibles.
- [Contrat](contracts/ci-pipeline.md) — commandes et ordre.
- [Validation](quickstart.md) — commandes locales sans socket.

Le contrôle après conception confirme que les outils ajoutés restent dans la CI et le tableau de bord, et que les tests de contrat n’ouvrent pas de socket.
