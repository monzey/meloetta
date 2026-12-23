# Contrat — Pipeline de vérification

## Workflow `.github/workflows/nix.yml`

Le workflow échoue si l’une des commandes suivantes échoue :

- `cargo +stable fmt --check`
- `cargo +stable clippy --all-targets --locked -- -D warnings`
- `npm --prefix dashboard run lint`
- `cargo deny check advisories` après installation de `cargo-deny`
- `npm --prefix dashboard run audit`
- le job `test` existant : `npm --prefix dashboard ci`, `npm --prefix dashboard test`, `npm --prefix dashboard run build`, puis `cargo +stable test --locked`
- le job `e2e` : build du tableau de bord, `cargo +stable build --locked`, puis `npm --prefix dashboard/e2e test`

`deny.toml` n’accepte une exception que sous la forme `{ id = "…", reason = "…" }` avec un motif non vide.

`dashboard/audit-exceptions.json` est un tableau d’objets `{ "id", "reason" }`. `reason` est non vide.

## Workflow `.github/workflows/release.yml`

Dans le job `build`, un même `run` contient, dans cet ordre d’apparition :

1. `npm --prefix dashboard ci`
2. `npm --prefix dashboard test`
3. `npm --prefix dashboard run build`

Ce `run` précède le `run` qui contient `cargo +stable test --locked`.

## Paquet et flake

- `package.nix` exécute `npm --prefix dashboard test` dans `preCheck`. `preBuild` conserve `npm --prefix dashboard run build`.
- `flake.nix` déclare `checks` pour `x86_64-linux` et `aarch64-linux`, chaque check `meloetta` étant le paquet `default` du même système.

## Test d’embarquement

`built_dashboard_and_assets_are_served_on_the_api_origin` échoue si `ASSETS` est vide. Sinon il exige un statut HTTP 200 pour `/` et pour chaque ressource sous `assets/`, et la présence d’un chemin `.js` et d’un chemin `.css` dans le HTML.

## Smoke navigateur

Le test charge l’origine servie par le binaire. Il attend :

- le titre accessible « Tableau de bord » ;
- le statut accessible « En direct » ;
- après activation de « Détails », le titre du ticket ;
- après activation de « Relancer », le texte « Relance demandée. Vérification au prochain cycle. »

## Section `WORKFLOW.md`

La commande documentée est exactement :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Le texte nomme `github_contract` et `ntfy_http_contract` comme cibles à socket, exécutées par le job `test` de `nix.yml`, et situe les tests `TcpListener` du projet dans `tests/github_contract/project.rs`.
