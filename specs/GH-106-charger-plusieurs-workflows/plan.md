# Plan — Charger plusieurs workflows avec leurs trackers configurés

**Branche** `meloetta/GH-106`

**Spécification** [spec.md](spec.md)

## Architecture

Réutiliser les boucles Rust de `src/orchestrator.rs` pour la cadence, les hooks,
les agents, les quotas et la reprise propres à chaque workflow. Placer les règles
de routage entre workflows, les réservations et le plafond d’agents dans un
coordinateur commun à l’instance. Les boucles démarrent les tentatives seulement
après la restauration de toutes leurs réservations.

`src/main.rs` charge les fichiers et leurs adaptateurs, lance les boucles et
diffuse les signaux. Les adaptateurs GitHub et de publication restent spécialisés
par workflow. En mode multi-workflows, les hooks et agents retirent de leur
environnement les variables d’accès de tous les workflows, suivant les mécanismes
existants. Un seul serveur optionnel présente un index des workflows et leurs
tableaux de bord aux chemins distincts.

## Contexte technique

Rust, Tokio, Axum, tests Cargo dans devenv si disponible. Aucune dépendance
supplémentaire. Les tests de GH-106 utilisent des doubles du tracker et de
l’agent, des dépôts Git locaux et des requêtes HTTP en mémoire.

## Contrôle de la constitution

Les §4.2, §5.1, §6.2 et §8 de Symphony gardent leurs garanties par workflow.
L’instance possède une seule autorité pour toute admission et le plafond global.
La reprise réutilise les fichiers privés existants conformément aux §8.4 et
§17.4. Les tests couvrent les démarrages, les retraits, les erreurs, les reprises
et la concurrence sans client GitHub réel. Le guide documente l’utilisation des
identifiants, les droits et les paramètres de l’instance.

## Phases et fichiers

1. Chargement et composition des workflows dans `src/main.rs` et
   `src/orchestrator.rs`, avec le contrôle des chemins dans `src/workspace.rs`.
2. Admettre les tickets via `src/orchestrator/coordination.rs` et appliquer
   la décision aux nouvelles tentatives, à la réconciliation et à la reprise.
3. Publier les vues HTTP dans `src/dashboard.rs` et adapter les liens relatifs
   dans `dashboard/src/live.js`. Libeller les motifs d’attente dans
   `dashboard/src/labels.js` et documenter le tout dans `README.md`.
4. Exécuter la [validation locale](quickstart.md) et utiliser la suite intégrale
   de `nix.yml` pour les contrats nécessitant des sockets.

## Artéfacts de conception

[Décisions](research.md), [modèle](data-model.md),
[contrat CLI et HTTP](contracts/instance.md) et [guide de validation](quickstart.md).
Les décisions de conception maintiennent les cinq principes de la constitution.
