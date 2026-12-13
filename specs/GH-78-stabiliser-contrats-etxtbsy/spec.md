# Spécification GH-78 — Stabiliser les tests de contrat d’agents

**Date** — 2026-12-13
**Statut** — Validée pour la planification

Les mainteneurs doivent pouvoir se fier aux résultats des tests parallèles sous Linux. Un faux agent temporairement occupé lors de son lancement peut actuellement masquer le résultat du scénario, par exemple un résultat manquant signalé comme un exécutable indisponible.

Ce ticket renforce les contrôles déterministes de [Symphony §17](../../SPEC.md#17-test-and-validation-matrix), notamment les validations de l’espace de travail (§17.2) et du lancement de l’agent (§17.5). Il préserve les contrats de [lancement (§10.1)](../../SPEC.md#101-launch-contract) et d’exécution [de l’agent (§10.7)](../../SPEC.md#107-agent-runner-contract).

## Scénarios utilisateur et tests

### US1 — Obtenir un résultat fiable avec des tests parallèles (P1)

Les mainteneurs exécutent les tests de contrat et obtiennent le résultat attendu pour chaque scénario, quel que soit l’ordre d’exécution.

**Test indépendant** — Lancer plusieurs fois les cibles Antigravity et Grok avec plusieurs tests actifs simultanément, puis exécuter la suite locale autorisée.

1. Quand plusieurs tests démarrent des faux agents en même temps, un lancement ne doit pas échouer parce qu’un autre processus conserve un accès en écriture au script.
2. Quand le nom du faux agent contient un espace, l’adaptateur doit lancer cet exécutable et traiter normalement sa réponse.
3. Quand un scénario produit un refus, un problème d’authentification, un résultat tronqué ou un autre échec attendu, le test doit vérifier le résultat prévu par son contrat.

### Cas limites

- Certaines cibles démarrent un sous-processus de test pour contrôler son environnement. Les scénarios doivent rester isolés entre les processus.
- Les contrôles de publication qui utilisent des sockets locaux sont exécutés par la CI.

## Exigences

- **FR-001** Les tests de contrat Antigravity et Grok doivent supprimer la course entre la préparation et le lancement de leurs faux exécutables.
- **FR-002** Les tests doivent conserver les scénarios existants, dont les noms d’exécutables contenant un espace.
- **FR-003** La revue doit examiner les autres tests qui emploient des scripts temporaires exécutables et corriger les préparations présentant le même risque.

## Critères de réussite

- **SC-001** Au moins 20 passages parallèles des deux cibles réussissent sous Linux sans échec au lancement dû à un script occupé.
- **SC-002** La suite locale autorisée réussit et les scénarios de publication utilisant les faux agents restent couverts par la CI.

## Hypothèses

- Les scripts simulant les agents sont disponibles dans les sources de test et les données de scénario restent propres à chaque test.
- Le périmètre porte sur les faux échecs issus de la préparation des tests. La classification des erreurs de lancement en production est évaluée lors de la planification.
