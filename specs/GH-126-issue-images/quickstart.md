# Quickstart — GH-126

## Prérequis

Dépôt Meloetta, `cargo` via devenv si l’environnement est disponible. Ne pas ouvrir de socket et ne pas lancer `github_contract`.

## Vérification locale

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Les tests d’images sont dans `--lib` (`attachments`, exclude, rendu) et dans `--test codex_contract`, `--test workflow`, `--test orchestration`.

## Résultats attendus

- Extraction, liste blanche, redirections sans jeton, signatures PNG/JPEG/WebP et rejet SVG `<!DOCTYPE` / `<!ENTITY>`.
- Un clone local ignore `.meloetta/` dans `git status` après écriture.
- Le prompt de tentative contient le chemin lorsqu’une image est matérialisée, et le listage des tickets n’incrémente pas cette matérialisation.
- Le premier `turn/start` Codex contient `localImage` pour un PNG et pas pour un SVG.

## Hors de cette commande

La suite HTTP GitHub réelle reste le job `test` de `.github/workflows/nix.yml` (`github_contract`).
