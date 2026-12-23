# Validation — Pipeline de vérification

Dans devenv si disponible, depuis la racine.

## Tableau de bord

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run lint
npm --prefix dashboard run audit
npm --prefix dashboard run build
```

Résultat attendu : les tests Node, Biome et l’audit passent, et `dashboard/dist` contient `index.html`.

## Rust sans socket

Compiler le tableau de bord avant cette commande, sinon le test d’embarquement échoue.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

Contrôles statiques :

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
```

Ne pas lancer `cargo test --locked` sans cibles, ni `nix build` : la vérification du paquet exécute `github_contract`.

## Smoke

Après le build du tableau de bord et `cargo build --locked` :

```sh
npm --prefix dashboard/e2e ci
npm --prefix dashboard/e2e test
```

Le binaire utilisé est `target/debug/meloetta`. Le test ouvre un port local : il est prévu pour la CI. S’il est bloqué dans cette copie, noter la commande et la cause.

## CI

La suite complète, y compris les sockets, `nix build` et `nix flake check`, s’exécute dans `nix.yml`.
