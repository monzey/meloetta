# Guide de validation rapide : Relance ciblée d’un ticket (GH-69)

## Prérequis

- Environnement `devenv` (Rust + Node.js 22) ou outils `cargo` et `npm` disponibles.
- Dépendances frontend installées (`npm --prefix dashboard ci`) pour les tests et la construction Vite.

## 1. Tests automatisés Rust (sans socket local)

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

Vérifie :
- `src/dashboard.rs` : routage `POST /api/v1/{issue_identifier}/retry`, vérification same-origin (`403`), méthodes refusées (`405`), codes `202` / `404` / `409` / `500` / `503` et exposition de `retryable`.
- `tests/workspace.rs` : retrait sûr de `.git/meloetta-local-handoff` (fichier régulier, absent, lien symbolique refusé, mauvais propriétaire refusé).
- `tests/orchestration.rs` : relance d’un ticket bloqué sans interrompre un autre ticket actif, avance d’une relance planifiée, réarmement d’une remise locale, journal `operator_retry_requested`, conflit `409` sur ticket actif ou non relançable, `404` sur ticket inconnu, respect de l’éligibilité / `blocked_by` / quotas / `max_concurrent_agents`.

## 2. Tests automatisés Frontend et build du tableau de bord

```sh
npm --prefix dashboard test
npm --prefix dashboard run build
```

Vérifie :
- `dashboard/src/live.test.js` : appel `POST /api/v1/{identifier}/retry`, encodage d’identifiant, gestion des statuts `202`, `409`, `404`, `403`, `500` et erreurs réseau.
- `dashboard/src/detail.test.js` : visibilité conditionnelle du bouton **Relancer** (affiché pour `failed`, `retrying`, `local_handoff` ; absent pour `running`, `review_ready`, `published`, `withdrawn`), retours visuels en cours / succès / erreur et transition interactive sans perturber le flux SSE.

## 3. Validation manuelle locale (optionnelle)

1. Lancer Meloetta avec le tableau de bord local : `meloetta --port 8080`.
2. Ouvrir `http://127.0.0.1:8080` et ouvrir le panneau **Détails** d’un ticket en échec définitif, en relance planifiée ou en remise locale.
3. Cliquer sur **Relancer** (ou exécuter `curl -i -X POST http://127.0.0.1:8080/api/v1/GH-69/retry`).
4. Vérifier la réponse `202 Accepted`, l’événement `operator_retry_requested` dans les journaux JSON, la mise à jour SSE en direct et la continuité des autres tentatives actives.

## 4. Références

- Spécification : [spec.md](spec.md)
- Contrat API et UI : [contracts/retry-api.md](contracts/retry-api.md)
- Modèle de données : [data-model.md](data-model.md)
