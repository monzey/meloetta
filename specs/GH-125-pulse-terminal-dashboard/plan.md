# Plan — Tableau de bord Pulse Terminal

**Ticket** : GH-125 · **Spécification** : [spec.md](spec.md) · **Date** : 2026-12-23

## Résumé

Remplacer la page HTML brute du hub multi-workflows par l’application SolidJS déjà embarquée, ajouter un catalogue JSON en lecture seule, et recomposer la vue opérations, le tiroir de détail et le responsive selon les tokens Pulse Terminal. Les routes HTTP et SSE existantes restent inchangées. L’instantané gagne des champs optionnels (créneaux, contexte de workflow, version).

## Contexte technique

**Langage** : Rust (édition 2024, toolchain stable) et JavaScript (Node 22, SolidJS 1.9, Vite 8). Aucune dépendance CSS ou UI, aucune police distante.

**Dépendances ajoutées** : aucune.

**Stockage** : aucun. Le catalogue est calculé à la lecture depuis les projections déjà en mémoire.

**Tests** : `npm --prefix dashboard test`, `npm --prefix dashboard run build`, puis la sélection Cargo locale sans socket (`--lib` couvre les nouveaux tests du routeur). Pas de `github_contract`, pas de `cargo test --locked` sans cibles, pas de `nix build`.

**Plateforme** : Linux, tableau de bord servi sur `127.0.0.1`.

**Contraintes** : same-origin inchangé pour POST ; contraste ≥ 4,5:1 ; `prefers-reduced-motion` ; rayons 4 px / 2 px ; bundle Vite servi tel quel sur `/` et `/workflows/<rang>/`.

**Échelle** : une instance, quelques workflows, 50 résultats conservés, timeline de 50 étapes.

## Contrôle de la constitution

- **I. Symphony** : §13.3, §13.4 et §13.5. Pas de changement d’éligibilité ni de cycle de vie.
- **II. Rust** : le routeur et le catalogue restent dans le crate Rust. L’interface reste le paquet `dashboard` existant.
- **III. devenv** : Node 22 et Rust sont déjà fournis. Aucune dépendance nouvelle dans `devenv.nix`.
- **IV. Indépendance des intégrations** : le catalogue ne reprend que des champs déjà publics (dépôt, chemin de workflow, activité assainie). Les secrets de limites de débit restent filtrés et ne sont pas recopiés dans le catalogue.
- **V. Validation** : tests Rust du catalogue et du HTML servi ; tests Node du compte à rebours, des filtres, du catalogue et des actions opérateur.

Gate avant recherche : pass. Aucune violation.

## Structure

```text
specs/GH-125-pulse-terminal-dashboard/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/workflows-catalog.md
└── tasks.md
src/dashboard.rs
src/orchestrator.rs
src/main.rs
dashboard/src/
dashboard/e2e/smoke.spec.js
README.md
```

## Conception

- [Recherche](research.md) — détection du mode, drain d’instance, créneaux, libellés.
- [Modèle](data-model.md) — catalogue, instantané étendu, filtres.
- [Contrat](contracts/workflows-catalog.md) — `GET /api/v1/workflows` et champs ajoutés.
- [Validation](quickstart.md) — commandes locales sans socket.

Le contrôle après conception confirme qu’aucune dépendance structurante n’est ajoutée et que les POST existants ne changent pas de forme.
