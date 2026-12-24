# Quickstart — GH-132

## Prérequis

Dépôt Meloetta, toolchain Rust du dépôt. Les tests nouveaux n’ouvrent pas de socket : ils scriptent le transport des pièces jointes.

## Vérification locale

Depuis la racine, dans devenv si l’environnement répond :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Pendant le développement, le filtre `attachments::` peut limiter `--lib` aux tests du module. Le contrôle de fin de ticket reste la commande ci-dessus, qui inclut aussi `first_turn_receives_raster_issue_images_and_keeps_svg_as_files` et `template_exposes_issue_attachments_and_stays_quiet_when_empty`.

Ne pas lancer `cargo test --locked` sans cibles, ni `github_contract`, ni `ntfy_http_contract`, ni `nix build` avec les tests du paquet.

## Résultats attendus

- Un asset de release du dépôt `acme/app` qui redirige vers `release-assets.githubusercontent.com` ou `objects.githubusercontent.com` est enregistré, le jeton n’est présent que sur le premier saut, et l’en-tête binaire n’est posé que pour l’URL d’API.
- Un lien `blob?raw=true` ou `/raw/` du même dépôt est demandé sur `raw.githubusercontent.com` avec le jeton au premier saut seulement.
- Un lien `[nom](https://github.com/user-attachments/files/…)` est téléchargé. Un lien vers un hôte externe ne crée pas d’entrée.
- Un commentaire d’issue partage le plafond de 8 téléchargements avec le corps.
- `%PDF-` devient `pdf`. Un `.txt` UTF-8 sans octet nul devient `txt`. Un ELF, un ZIP ou un texte avec octet nul devient `invalid_format`.
- Le premier tour Codex ne reçoit pas le PDF ni le texte en `localImage`.

## Hors de ce guide

La suite HTTP réelle des adaptateurs reste le job `test` de `.github/workflows/nix.yml`.
