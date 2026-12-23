# Plan GH-129
## Contexte et structure
Réutiliser Solid et CSS dans dashboard/src, le catalogue Rust de src/dashboard.rs et les tests Node et Playwright existants. Comparer les quatre PNG locaux, traiter hub, opérations, détail puis mobile.
## Constitution avant et après conception
Symphony §13 reste facultatif. Rust conserve la projection et ses adaptateurs, sans nouvelle dépendance. Utiliser le profil devenv et couvrir les comportements par les tests du quickstart.

La projection reçoit la durée et l’agent déjà calculés dans src/orchestrator.rs et le plafond de tours de la configuration. Les données restent facultatives pour les historiques précédents. Les décisions de relance et le calcul des cumuls sont inchangés.
