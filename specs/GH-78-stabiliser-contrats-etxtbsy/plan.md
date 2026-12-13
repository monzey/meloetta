# Plan GH-78 — Stabiliser les tests de contrat d’agents

**Spécification** — [GH-78](spec.md)

## Résumé

Faire pointer les exécutables de test Antigravity et Grok vers les fixtures exécutables déjà versionnées. Les liens symboliques dans les répertoires propres à chaque test conservent les noms contenant un espace. Appliquer le même principe aux deux scénarios de publication et au hook du test d’espace de travail.

## Contexte technique

- Tests d’intégration Rust (édition 2024) avec Cargo, Tokio et les répertoires temporaires existants.
- CI sur Linux x86_64 et aarch64. Le paquet Nix inclut `tests/` et prépare les shebangs des fixtures.
- Les scénarios locaux suivent la sélection de cibles imposée par le ticket. Les tests de publication restent dans la suite complète de CI.

## Vérification de la constitution

| Principe | Application |
| --- | --- |
| I. Conformité à Symphony | Les sections 17.2 et 17.5 restent couvertes, ainsi que le lancement et l’exécution des agents des sections 10.1 et 10.7. |
| II. Rust | Les tests gardent leurs points d’entrée Rust et leurs doubles shell existants. |
| III. devenv | Le guide utilise Cargo dans devenv quand l’environnement est accessible. |
| IV. Indépendance | Les doubles et les liens symboliques sont confinés aux tests. |
| V. Validation | Les assertions existantes, la suite locale et les passages concurrents vérifient la correction. |

La conception conserve les interfaces et la configuration en vigueur. Aucune nouvelle dépendance n’est nécessaire.

## Étapes et fichiers

1. [Recherche](research.md) — vérifier tous les scripts préparés à l’exécution et la classification des erreurs de lancement.
2. [Conception](data-model.md) — conserver les données dans les répertoires de scénario et séparer le script partagé des fichiers propres à chaque cas.
3. Implémenter les liens dans `tests/antigravity_contract.rs`, `tests/grok_contract.rs`, `tests/github_contract.rs` et `tests/workspace.rs`. Ajouter à `tests/fixtures/` le script qui crée le marqueur du test de hook.
4. Suivre le [guide de validation](quickstart.md) pour les contrôles locaux et remettre la PR après validation de la CI.

La vérification de la constitution après conception confirme que les cas de lancement et d’échec gardent les mêmes assertions.
