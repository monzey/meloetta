# Validation GH-137

Prérequis : environnement devenv du dépôt, ou une chaîne Cargo équivalente. Aucun socket n’est ouvert par les commandes ci-dessous.

Schéma :

```sh
cargo test --locked --test workflow -- automatic_review
```

Attendu : la liste absente, vide ou valide est acceptée. Une liste inconnue, dupliquée ou hors des agents configurés est refusée. `preference()` suit l’ordre déclaré.

Orchestration :

```sh
cargo test --locked --test orchestration -- automatic_review_quota
```

Attendu :

- le relecteur principal suspendu laisse partir la revue sur le repli capable de publier, avec reprise `agent_quota_exhausted`, avant son reset ;
- un accord après cette bascule respecte une borne d’un tour ;
- un repli sans publication ne démarre pas ;
- si tous les agents de la préférence sont suspendus, `agent_quota_wait` suit l’échéance la plus proche, puis la même revue reprend.

Contrôle local du ticket, sans `github_contract` ni `ntfy_http_contract` :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test build_version --test claude_contract \
  --test cli --test ci_contract --test codex_contract --test grok_contract \
  --test multi_workflow --test ntfy_contract --test orchestration \
  --test release_contract --test speckit --test workflow --test workspace
```

La suite complète reste celle du job `test` de `.github/workflows/nix.yml`.
