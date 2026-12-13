# Plan GH-99 — Quota malgré un refus headless

**Branche** : `meloetta/GH-99` | **Date** : 2026-12-13 | **Spec** : [spec.md](spec.md)

## Résumé

Un tour Antigravity qui porte un quota explicite et un refus headless est classé `QuotaExhausted`, avec l’échéance annoncée. L’orchestrateur suspend déjà l’agent et reprend le ticket sur l’agent suivant sans délai de relance. Le correctif reste dans le classement du tour. Voir [recherche](research.md), [modèle](data-model.md), [contrat](contracts/classification.md) et [validation](quickstart.md).

## Contexte technique

**Langage** : Rust (édition du dépôt), Tokio, temps UTC via `time`.

**Dépendances** : aucune nouvelle. Le classement réutilise `Outcome::QuotaExhausted` et `Diagnostic`.

**Stockage** : aucun. L’échéance reste celle déjà enregistrée par la suspension d’agent.

**Tests** : Cargo, faux exécutable `tests/fixtures/fake_antigravity.sh`.

**Plateforme** : le service d’orchestration Linux déjà livré.

**Objectifs** : le classement d’un tour ne change pas le coût du tour. Pas d’objectif de débit nouveau.

**Contraintes** : ne pas modifier l’ordre `agent.kind` / `agent.fallback` ni le sort d’un refus, d’une authentification ou d’une erreur d’outil hors de ce cas. Les tests locaux n’ouvrent pas de socket (`github_contract` reste en CI).

**Périmètre** : `src/adapters/antigravity.rs`, `tests/antigravity_contract.rs`, `tests/fixtures/fake_antigravity.sh`, `tests/orchestration.rs`.

## Constitution

- I. Symphony §§ 8.4 et 17.4. Le quota explicite reste le seul signal de suspension. Le choix de priorité (quota avant refus headless, authentification toujours au-dessus) est documenté dans [research.md](research.md).
- II–III. Rust et Cargo. Les tests s’exécutent dans devenv quand il est disponible.
- IV. Le classement reste dans l’adaptateur Antigravity. L’orchestrateur consomme l’`Outcome` existant. Les tests utilisent des doubles locaux.
- V. Le scénario nominal (quota et refus, avec échéance) et les échecs conservés (refus seul, authentification, erreur d’outil) sont couverts. La bascule et l’absence de bascule le sont aussi.

Revue après conception : aucune violation. Aucune nouvelle dépendance.

## Structure

```text
specs/GH-99-quota-soft-refusal/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/classification.md
└── tasks.md
src/adapters/antigravity.rs
tests/antigravity_contract.rs
tests/fixtures/fake_antigravity.sh
tests/orchestration.rs
```

Le dépôt est un service Rust unique. Pas de nouveau module.

## Conception

Le classement d’un tour retient le quota explicite lorsqu’il coexiste avec un refus headless. L’échéance vient du signal de quota. L’authentification reste prioritaire. Une erreur d’outil qui n’est pas un refus ignore une formule de quota isolée et reste transitoire. `soft-denying` est reconnu comme le soft-refus déjà couvert par `soft-denied`.

Aucune modification de `src/orchestrator.rs` : `Outcome::QuotaExhausted` suspend l’agent, journalise `agent_quota_exhausted` et relance le ticket avec un délai nul.
