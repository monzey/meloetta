# Plan — Profil GitHub et posture de sécurité (GH-83)

[Spécification](spec.md) · 2026-12-13

## Résumé et contexte technique

Documenter l’implémentation Rust existante dans trois fichiers Markdown. Les
sources et tests servent de référence pour les diagnostics, les schémas des
outils, le routage et les refus headless. Les tests Cargo locaux sélectionnent
les cibles prescrites par le workflow. La suite intégrale passe en CI.

## Constitution

- **I** Le profil rend vérifiables les choix des §10.5, §11.2–11.4 et §15.1–15.5.
  Le §18.2 identifie les extensions et restrictions du profil Meloetta.
- **II–III** Le service et sa configuration devenv restent inchangés. Cargo
  valide les tests existants sans nouvelle dépendance.
- **IV** Le profil conserve la distinction entre le contrat du tracker et le
  périmètre des opérations GitHub exécutées par l’hôte.
- **V** Aucun changement de comportement. Comparer les documents aux sources
  et vérifier les liens ainsi que les tests existants.

## Structure et phases

| Phase | Sortie |
| --- | --- |
| Recherche | [Sources et décisions](research.md) |
| Conception | [Objets documentés](data-model.md), [contrat documentaire](contracts/documentation.md) et [guide de validation](quickstart.md) |
| US1 | `docs/github-adapter-profile.md` et lien dans `README.md` |
| US2 | Posture de confiance et d’approbation dans `README.md` |
| US3 | Introduction et concurrence dans `README.md`, inventaire des extensions dans `SPEC.md` |

La conception répond aux cinq principes. Les interfaces décrites existent
déjà et restent couvertes par les tests du dépôt.
