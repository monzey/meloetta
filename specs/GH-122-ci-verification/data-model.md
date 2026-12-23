# Modèle — Pipeline de vérification

## Contrôle

Un contrôle appartient à un workflow (vérification, publication ou paquet Nix). Il a une commande et un effet : échec du job ou de la dérivation si le résultat est non conforme.

Règles :

- Le formatage Rust et Clippy couvrent toutes les cibles du paquet verrouillé. Clippy refuse les avertissements.
- Le lint JavaScript couvre `dashboard/src/`.
- L’audit Rust ne consulte que les avis de sécurité.
- L’audit Node et l’audit Rust partagent la règle d’exception ci-dessous.

## Exception d’audit

- `id` : identifiant non vide (`RUSTSEC-…`, `GHSA-…` ou identifiant npm).
- `reason` : motif non vide.

Une vulnérabilité dont l’identifiant n’a pas d’exception, ou dont le motif est vide, fait échouer le contrôle. Une exception ne couvre pas un autre identifiant.

## Cible de test

- Nom Cargo (`--lib`, `--bins` ou `--test <nom>`) ou suite npm.
- `socket` : oui pour `github_contract` et `ntfy_http_contract`, non pour les autres cibles d’intégration actuelles.
- Les tests `TcpListener` du suivi de projet appartiennent à `github_contract` (`tests/github_contract/project.rs`).

La commande locale contient exactement les cibles `socket = non`.

## Parcours navigateur

- Binaire : `meloetta` compilé après le build Vite.
- État initial : reprise d’un ticket `GH-122` non dû immédiatement, jeton factice.
- Observations : titre « Tableau de bord », statut « En direct », titre du détail, message « Relance demandée. Vérification au prochain cycle. »
