# Recherche — Pipeline de vérification

## Décision : Biome pour `dashboard/src/`

- **Décision** : `@biomejs/biome` en dépendance de développement, script `lint` = `biome lint src`.
- **Raison** : un seul outil, configuration courte, échec non nul sur erreur. Le lint ne reformate pas la suite existante.
- **Alternatives** : ESLint demande une pile de plugins pour Solid. Le ticket accepte les deux.

## Décision : cargo-deny pour les avis Rust

- **Décision** : `cargo deny check advisories` avec `deny.toml`. Chaque entrée de `advisories.ignore` est une table `{ id, reason }` au motif non vide. Pas de contrôle de licences dans ce ticket.
- **Raison** : la justification est un champ du fichier, et la commande échoue sur un avis non listé.
- **Alternatives** : `cargo audit` ignore via un fichier moins structuré. Écarté.

## Décision : audit npm avec exceptions motivées

- **Décision** : `npm audit --json` lu par `dashboard/scripts/audit.mjs`. Chaque vulnérabilité doit correspondre à une entrée `{ id, reason }` de `dashboard/audit-exceptions.json`, motif non vide. Une exception couvre aussi les paquets qui ne font que dépendre de l’avis justifié. Le fichier retient `GHSA-wp8c-jm64-5g84` : `parse5` 7.3.0 n’est chargé qu’à la compilation, et le correctif 8.1.1 n’est pas chargeable en CommonJS par `babel-plugin-jsx-dom-expressions`. `solid-js` 1.9.21 et `vite` 8.4.5 corrigent les autres avis.
- **Raison** : `npm audit` seul ne porte pas de motif. Le script rend l’exception explicite et fait échouer le reste.
- **Alternatives** : `audit-ci`. Dépendance supplémentaire inutile pour une liste vide.

## Décision : Playwright hors du paquet Nix

- **Décision** : `@playwright/test` vit dans `dashboard/e2e/package.json`. `package.nix` ne l’installe pas. Le job `e2e` de `nix.yml` installe Chromium, compile le binaire debug après `npm run build`, puis lance le smoke.
- **Raison** : le post-install de Playwright télécharge un navigateur et casserait la construction Nix hors ligne. Le smoke doit quand même viser le binaire réel.
- **Alternatives** : lancer Playwright depuis `dashboard/package.json` avec `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD`. Plus fragile pour `importNpmLock`.

## Décision : ordre de publication et test d’embarquement

- **Décision** : dans `release.yml`, installer Node, puis `npm --prefix dashboard ci`, `test` et `run build`, puis `cargo +stable test --locked`. Supprimer le second build du tableau de bord devenu redondant. Le test Rust échoue si `ASSETS` est vide.
- **Raison** : `build.rs` embarque `dashboard/dist` au moment de la compilation des tests. Un retour anticipé sur `ASSETS.is_empty()` faisait passer le test en 503.

## Décision : Nix

- **Décision** : `preCheck` exécute `npm --prefix dashboard test`. `preBuild` compile déjà le tableau de bord, donc `cargo test` du paquet embarque les fichiers. `checks.<système>.meloetta` pointe vers `packages.<système>.default`.
- **Raison** : `nix build` et `nix flake check` construisent alors la même dérivation, qui exécute les deux suites.

## Décision : smoke

- **Décision** : le test écrit un workflow temporaire et un fichier `.meloetta-recovery-<hash>.json` pour un ticket `GH-122`, démarre `meloetta` sur un port éphémère, attend le journal `dashboard_listening`, puis Playwright vérifie le titre rendu, le statut « En direct » (posé seulement par l’événement SSE `state`), le détail et le message « Relance demandée ».
- **Raison** : le statut « En direct » ne change pas lors du simple `fetch` de l’état. La relance confirmée par l’interface n’attend pas la fin d’une tentative d’agent. Le jeton est factice.
- **Alternatives** : servir le routeur de test sans le binaire. Le ticket exige le binaire réel.

## Décision : section Vérifications

- **Décision** : la commande locale liste, dans l’ordre alphabétique des cibles d’intégration, toutes les cibles qui ne lient pas de socket, y compris `ci_contract`. Elle exclut `github_contract` et `ntfy_http_contract`. Elle précise que les `TcpListener` du projet sont dans `tests/github_contract/project.rs`.
- **Raison** : `src/adapters/github/project.rs` ne contient pas de test qui lie un socket. Les documenter à cet emplacement contredirait les cibles réelles.
