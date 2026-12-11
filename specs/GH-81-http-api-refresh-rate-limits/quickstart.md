# Guide de validation — Conformité API HTTP Symphony §13.7.2 (GH-81)

Ce guide permet de vérifier localement tous les critères d’acceptation de [spec.md](spec.md) et du [contrat HTTP v1](contracts/http-api.md).

## 1. Vérifications automatisées (sans socket local)

Exécuter les tests Rust ciblés (sans `github_contract`) et les tests SolidJS du tableau de bord :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace

npm --prefix dashboard test
```

Résultats attendus :
- Les tests unitaires de `src/dashboard.rs` valident `POST /api/v1/refresh` (nominal corps vide et `{}`, coalescing puis réarmement après fin du cycle, `403 Forbidden` cross-origin, `405 Method Not Allowed` sur `GET`, `400 Bad Request` sur corps invalide/inconnu, `503 Service Unavailable` sur canal fermé) ainsi que `rate_limits` (initial `null`, assainissement des secrets/en-têtes, conservation des compteurs numériques), `session_id` et `state`.
- Les tests d’intégration de `tests/orchestration.rs` valident le réveil immédiat d’un cycle `reconcile` + `poll` sans attendre `poll_interval`, le coalescing face à des rafales concurrentes, la propagation de `rate_limits` depuis `SessionEvent::Metrics`, et l’évolution de `session_id` (`null` → actif) et `state` (initial → rafraîchi) sur `GET /api/v1/state` et `GET /api/v1/{issue_identifier}`.
- Les tests du tableau de bord SolidJS (`npm --prefix dashboard test`) passent sans régression.

## 2. Vérification manuelle locale (avec serveur `--port`)

Démarrer Meloetta sur un port local (ex. `8080`) :

```sh
cargo run --locked -- --port 8080
```

1. Consulter l’état initial et vérifier la présence de `rate_limits` ainsi que `session_id` et `state` sur les entrées `running` :
   ```sh
   curl -s http://127.0.0.1:8080/api/v1/state | jq '{rate_limits, running: [.running[] | {issue_identifier, session_id, state}]}'
   ```
2. Déclencher un rafraîchissement immédiat (`202 Accepted`) :
   ```sh
   curl -i -X POST http://127.0.0.1:8080/api/v1/refresh
   ```
3. Vérifier le rejet d’une méthode non autorisée (`405 Method Not Allowed`) :
   ```sh
   curl -i http://127.0.0.1:8080/api/v1/refresh
   ```
4. Vérifier le rejet cross-origin (`403 Forbidden`) :
   ```sh
   curl -i -X POST -H 'Origin: https://evil.example' http://127.0.0.1:8080/api/v1/refresh
   ```
