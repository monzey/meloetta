<p align="center">
  <img src="https://raw.githubusercontent.com/PokeAPI/sprites/master/sprites/pokemon/other/official-artwork/648.png" width="96" alt="Meloetta" />
</p>

<h1 align="center">Meloetta</h1>

<p align="center">
  Orchestrateur en <strong>Rust</strong> qui pilote des sessions d’agents IA depuis <strong>GitHub Issues</strong> et <strong>GitHub Projects v2</strong>, avec un workspace Git isolé par ticket et un packaging <strong>Nix</strong>.
</p>

<p align="center">
  <a href="https://github.com/monzey/meloetta/actions/workflows/nix.yml"><img src="https://github.com/monzey/meloetta/actions/workflows/nix.yml/badge.svg?branch=main" alt="CI" /></a>
  <a href="https://github.com/monzey/meloetta/releases"><img src="https://img.shields.io/github/v/release/monzey/meloetta" alt="Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="Licence Apache-2.0" /></a>
</p>

---

## En bref

Meloetta surveille vos dépôts GitHub, prépare automatiquement une copie de travail dédiée par ticket et orchestre l’exécution d’agents de code en parallèle selon une [concurrence configurable](docs/operations.md#concurrence) (`codex` par défaut).

- **Pilotage GitHub natif** — Routing par labels GitHub Issues ou colonnes Kanban [GitHub Projects v2](docs/operations.md#utiliser-github-projects-v2-comme-tracker), gestion des [dépendances d’issues](docs/operations.md#dépendances-dissues-github) et support [multi-workflows](docs/operations.md#charger-plusieurs-workflows).
- **Multi-agents** — Compatible avec **Codex** (par défaut), [**Claude Code CLI**](docs/cli-agents.md#utiliser-claude-code-cli), [**Google Antigravity CLI**](docs/cli-agents.md#utiliser-google-antigravity-cli) et [**Grok CLI**](docs/cli-agents.md#utiliser-grok-cli), avec [bascule automatique après quota](docs/cli-agents.md#reprendre-un-ticket-après-épuisement-dun-quota).
- **Résilient en continu** — Workspaces isolés avec [hooks de cycle de vie](docs/operations.md#configurer-les-hooks-du-cycle-de-vie-des-workspaces), [reprise après redémarrage](docs/operations.md#reprendre-après-un-redémarrage), [plafond d’échecs](docs/operations.md#plafond-déchecs-consécutifs) et [arrêt progressif](docs/operations.md#arrêt-progressif-avant-maintenance).
- **Pièces jointes des tickets** — Les images, PDF et fichiers texte cités dans l’issue, ses commentaires ou une revue sont téléchargés dans la copie, ignorés par Git, et exposés aux agents. Les assets de release et les liens bruts du dépôt sont acceptés. Codex reçoit en plus les images matricielles au premier tour.
- **Observabilité & distribution** — [Tableau de bord local](docs/dashboard.md), [notifications `ntfy`](docs/operations.md#recevoir-des-notifications-via-ntfy), binaire statique Linux (`x86_64` / `aarch64`) et flake **NixOS / Home Manager**.

### Navigation rapide

[Installation Nix](#installer-avec-nixos-ou-home-manager) · [Binaire statique](#installer-le-binaire) · [Lancer le service](#lancer-le-service) · [Documentation](#documentation) · [Licence](#licence)

## Installer avec NixOS ou Home Manager

Le flake fournit un paquet pour `x86_64-linux` et `aarch64-linux`.
Ajoute Meloetta aux entrées de ton flake.

```nix
inputs.meloetta.url = "github:monzey/meloetta";
```

Dans un module qui reçoit `pkgs` et a accès à `inputs`, ajoute le paquet à
`environment.systemPackages` pour NixOS (ou `home.packages` pour Home Manager).

```nix
environment.systemPackages = [
  inputs.meloetta.packages.${pkgs.stdenv.hostPlatform.system}.default
];
```

Sans flakes, utilise `pkgs.callPackage /chemin/vers/meloetta/package.nix { }`
avec une version de Nixpkgs capable de compiler les dépendances Rust du projet.
Si ton module attend `inputs` en argument, transmets-le via `specialArgs`
(NixOS) ou `extraSpecialArgs` (Home Manager).

Après application, vérifie l’installation avec `meloetta --version` (ou `-V`).
Le paquet fournit Git et Bash à Meloetta. Installe et authentifie séparément
l’agent choisi (`codex login`, `agy`, `claude auth login` ou `grok login`).
Depuis un clone local, `nix build` permet de tester le paquet avec
`./result/bin/meloetta --version`.

## Installer le binaire

Identifie l’architecture du serveur Linux avec `uname -m` :

| Résultat | Archive |
| --- | --- |
| `x86_64` | `meloetta-vX.Y.Z-linux-x86_64-musl.tar.gz` |
| `aarch64` (ARM64) | `meloetta-vX.Y.Z-linux-aarch64-musl.tar.gz` |

Télécharge l’archive et son `.sha256` depuis la même
[GitHub Release](https://github.com/monzey/meloetta/releases), puis installe le binaire :

```sh
archive="meloetta-vX.Y.Z-linux-$(uname -m)-musl.tar.gz"
sha256sum -c "$archive.sha256" &&
  tar -xzf "$archive" meloetta &&
  install -Dm755 meloetta "$HOME/.local/bin/meloetta" &&
  "$HOME/.local/bin/meloetta" --version
```

Le binaire statique fonctionne sans Nix, Rust ni Node.js. Seuls `git`, `bash`
et l’agent sélectionné doivent être présents dans le `PATH`.

## Lancer le service

1. Prépare un clone local du dépôt à traiter et configure [WORKFLOW.md](WORKFLOW.md)
   (dépôt GitHub, étiquette de routage ou projet Kanban, et racine d’espaces de travail
   située hors du dépôt source).
2. Exporte un jeton GitHub limité à la lecture des Issues dans `MELOETTA_GITHUB_TOKEN`
   et applique le routage aux tickets voulus.
3. Lance `meloetta` depuis la racine du clone (ou `meloetta /chemin/vers/WORKFLOW.md --port 8080`).

Dans le workflow, une racine d’espaces de travail relative est résolue depuis
le dossier du fichier sélectionné ; une source relative est résolue depuis le
répertoire courant. Les deux acceptent `~` et `$VAR`.

## Documentation

| Guide | Contenu |
| --- | --- |
| [Exploitation et workflows](docs/operations.md) | GitHub Projects v2, multi-workflows, concurrence, hooks, plafond d’échecs, arrêt progressif (`drain`), reprise après redémarrage, dépendances d’issues et notifications `ntfy`. |
| [Agents pris en charge](docs/cli-agents.md) | Configuration et permissions headless de Google Antigravity, Grok, Claude Code et bascule après épuisement de quota. |
| [Publication et revue sur GitHub](docs/github-publish.md) | Publication de PR, forks, règles de branches, suivi de CI, revue automatique et signalement des blocages. |
| [Tableau de bord local et API HTTP](docs/dashboard.md) | Interface Pulse Terminal, endpoints locaux (`refresh`, `retry`, `drain`), build du dashboard et dépannage des statuts courants. |
| [Posture de confiance et de sécurité](docs/security.md) | Espaces de travail, secrets, pièces jointes, matrice d’approbations/sandbox, configuration Codex, durcissement et compatibilité Symphony. |
| [Adaptateur GitHub Issues](docs/github-adapter-profile.md) | Routage, quotas, diagnostics et outils natifs GitHub Issues. |
| [Adaptateur GitHub Projects v2](docs/github-project-adapter-profile.md) | Colonnes `Status`, priorités, remise en revue et blocage par colonne. |
| [Publier une version](docs/releasing.md) | Workflow de release Linux et mise à jour automatique dans Bonsly. |

## Licence

Meloetta est distribué sous licence [Apache-2.0](LICENSE). Les mentions
d’attribution de Symphony et de Spec Kit figurent dans [NOTICE](NOTICE).
Les fichiers repris de Spec Kit restent soumis à leur [licence MIT](LICENSES/spec-kit-MIT.txt).
