# Plan — Plafond d’échecs consécutifs par ticket (GH-71)

**Branche** `meloetta/GH-71` · [Spécification](spec.md)

## Résumé et contexte technique

Rust, Tokio, Serde, Tracing, Cargo, SolidJS/Vite (`dashboard`) et devenv. Le champ optionnel `agent.max_consecutive_failures` (`Option<u64>`) est ajouté à `AgentSettings` dans `src/workflow.rs`, validé comme entier strictement positif (`>= 1`) au chargement et au rechargement à chaud. L’orchestrateur (`src/orchestrator.rs`) transporte un compteur `consecutive_failures: u64` sur chaque tentative en cours (`Running`) et chaque relance en attente (`Retry`), et le persiste de façon rétrocompatible dans `src/orchestrator/recovery.rs` (`SavedRetry`). Le compteur est incrémenté uniquement sur les échecs imputables au ticket (`Outcome::Transient` hors passage en `ci_waiting`, `ReviewOutcome::Failed` et `ReviewOutcome::Changed`), reste inchangé sur les attentes non imputables (`agent_quota_exhausted`, `agent_quota_wait`, `slot_unavailable`, `ci_waiting`, `ci_check_unavailable`, `issue_refresh_failed` avant lancement, `continuation`, `publication_agent_required`, `pr_merge_conflict`, `attempt_interrupted`), et repart à `0` sur tout nouveau lancement après remise réussie (`review_ready` / `local_handoff`), retrait/nouvelle révision humaine ou relance manuelle. Lorsque le plafond est atteint, le ticket bascule en échec définitif (`failed`) avec le motif `max_failures_reached`, met à jour le tableau de bord, bloque le ticket en mémoire et réutilise `report_blocked` si `github_publish.blocked` est actif. En cas d’abaissement du plafond par rechargement à chaud, les relances non-CI déjà au-delà du nouveau plafond sont réveillées immédiatement pour réconciliation et bascule sans lancer de nouvelle tentative. Le libellé français de `max_failures_reached` est ajouté dans `dashboard/src/labels.js` et `src/adapters/github/publish/blocked.rs`, et la fonctionnalité est documentée dans `README.md`.

## Vérification de la constitution

- **I. Conformité à Symphony** : Les sections Symphony (§5.3.5, §5.5, §6.2, §7.1–§7.4, §8.4, §13.1, §14.1–§14.4, §17.1, §17.4) et les choix d’implémentation (code `max_failures_reached`, liste des exclusions, réveil immédiat lors d’un abaissement à chaud, persistance rétrocompatible) sont documentés avant codage.
- **II. Implémentation en Rust** : Toute la logique métier (configuration, orchestration, reprise, formatage de blocage) est implémentée en Rust et testée via Cargo ; seule la table de libellés du tableau de bord existant (`dashboard/src/labels.js`) est étendue en JavaScript avec test `node --test`.
- **III. Environnement devenv** : Aucune nouvelle dépendance Rust ni JS ; l’environnement devenv existant suffit.
- **IV. Indépendance des intégrations** : Le comptage et la décision d’arrêt restent entièrement confinés au cœur d’orchestration (`src/orchestrator.rs` et `src/orchestrator/recovery.rs`). Le signalement optionnel sur GitHub passe par l’interface interne existante `Agent::report_blocked`. Tous les tests d’orchestration utilisent des doubles locaux sans socket.
- **V. Validation des comportements** : Chaque exigence observable (parsing/validation, rechargement à chaud, plafond sur échecs transitoires/CI/mixtes, exclusions quota/créneau/CI waiting, réinitialisation après `review_ready`/`local_handoff`/révision/relance manuelle, persistance de reprise, libellé tableau de bord et commentaire GitHub) est couverte par des tests automatisés.

## Phases de conception

- [Recherche](research.md) — choix du code de motif, périmètre exact des incréments/exclusions, rechargement à chaud et compatibilité de reprise.
- [Modèle de données](data-model.md) — `AgentSettings`, `Running`, `Retry`, `SavedRetry` et transitions du compteur.
- [Contrat observable](contracts/failure-limit.md) — schéma YAML, motif `max_failures_reached`, journaux, tableau de bord et format de reprise.
- [Guide de validation](quickstart.md) — commandes Cargo sans socket et tests du tableau de bord.

## Fichiers concernés

| Zone | Fichiers |
| --- | --- |
| Configuration et validation | `src/workflow.rs`, `tests/workflow.rs` |
| Orchestration et persistance de reprise | `src/orchestrator.rs`, `src/orchestrator/recovery.rs`, `tests/orchestration.rs` |
| Libellé de blocage GitHub | `src/adapters/github/publish/blocked.rs`, `src/adapters/github/publish/tests.rs` |
| Tableau de bord | `dashboard/src/labels.js`, `dashboard/src/labels.test.js` |
| Documentation utilisateur | `README.md` |

## Re-vérification post-conception

La conception respecte intégralement les principes I à V de la constitution. Aucune nouvelle dépendance ni nouvelle permission externe n’est requise.
