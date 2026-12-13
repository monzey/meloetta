# Guide de validation rapide — Notifications ntfy (GH-50)

## Prérequis

- Environnement Rust / Cargo (dans `devenv` si disponible).
- Un topic `ntfy` (public ou auto-hébergé) uniquement pour un essai manuel réel ; les tests automatisés n’exigent aucun service externe.

## Configuration minimale dans `WORKFLOW.md`

```yaml
notifications:
  ntfy:
    url: $MELOETTA_NTFY_URL
    token: $MELOETTA_NTFY_TOKEN
    events: [pr_published, review_ready]
    timeout_ms: 10000
```

Exporter côté hôte avant de lancer Meloetta :

```sh
export MELOETTA_NTFY_URL="https://ntfy.example/meloetta-topic-prive"
export MELOETTA_NTFY_TOKEN="tk_votre_jeton"
```

## Vérifications automatisées locales (sans socket)

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test claude_contract --test codex_contract --test grok_contract \
  --test ntfy_contract --test orchestration --test speckit --test workflow --test workspace
```

Vérifier la compilation de la cible HTTP sur socket local sans ouvrir de socket localement :

```sh
cargo test --locked --no-run --test ntfy_http_contract
```

## Vérification complète en CI

Le job `test` de `.github/workflows/nix.yml` exécute `cargo +stable test --locked`, couvrant l’ensemble de la suite dont `ntfy_http_contract` (requêtes `POST` réelles, en-têtes `Title`/`Click`/`Authorization`, timeout réel et expurgation d’URL sur erreur réseau) et `github_contract`.

## Résultats attendus

1. Validation et rechargement à chaud : les configurations valides sont acceptées et appliquées à chaud ; les configurations invalides sont rejetées sans perdre la configuration active précédente.
2. Orchestration : `pr_published` et `review_ready` sont émis et dédupliqués par `(kind, issue_id, commit)` ; `ci_failed`, `attempt_failed` (incluant `max_failures_reached` et `review_pull_blocked`) et `quota_wait` (dédupliqué par `due_at`) ne sont émis que s’ils sont souscrits.
3. Non-blocage et saturation : une file saturée ou un notificateur bloqué/en échec n’interrompt ni ne bloque la boucle d’orchestration.
4. Confidentialité : aucune variable `$VAR_NAME` de notification n’est présente dans les hooks ni dans les sous-processus `codex`, `antigravity`, `grok` et `claude`, et aucun diagnostic n’expose le jeton ni l’URL complète du topic.
