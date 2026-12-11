# Guide de validation — Signaler les blocages définitifs sur le ticket GitHub (GH-70)

## Prérequis

- Chaîne Rust/Cargo dans `devenv` (si disponible) ou environnement local.
- Pour un essai réel sur GitHub : `MELOETTA_GITHUB_TOKEN` (lecture issues) et `MELOETTA_GITHUB_PUBLISH_TOKEN` (`Contents: Read and write`, `Pull requests: Read and write`, `Issues: Read and write`).

## Vérifications automatisées locales (sans socket)

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Contrôle de compilation des cibles de test (y compris `github_contract`, sans exécuter de socket) :

```sh
cargo check --locked --tests
```

## Vérification du contrat HTTP GitHub (en CI `nix.yml`)

La cible `github_contract` utilise des sockets locaux et s’exécute dans le job `test` de `.github/workflows/nix.yml` :
- Vérifie les requêtes `GET /issues/{n}`, `POST /issues/{n}/labels`, `GET /issues/{n}/comments` (avec pagination) et `POST /issues/{n}/comments`.
- Vérifie l’idempotence du label, la déduplication du commentaire, l’absence d’appel sans configuration et la gestion des erreurs HTTP / limites de débit.

## Scénario opérateur bout-en-bout

1. Ajouter `github_publish.blocked` (`label: meloetta-blocked`, `comment: true`) dans `WORKFLOW.md` (à froid ou à chaud).
2. Déclencher un échec définitif sur un ticket ouvert (ex. refus de permission headless).
3. Constater sur l’issue GitHub : présence du label `meloetta-blocked`, conservation du label de routage, et publication d’un unique commentaire synthétique sanitisé.
4. Vérifier qu’un redémarrage de Meloetta ne relance pas le ticket tant que `meloetta-blocked` est présent.
5. Corriger la cause, retirer `meloetta-blocked` sur GitHub, puis relancer/laisser Meloetta reprendre le ticket.
