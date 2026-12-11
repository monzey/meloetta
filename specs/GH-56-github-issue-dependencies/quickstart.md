# Validation — GH-56

Depuis la racine du dépôt, avec devenv et les sockets locaux disponibles, lancer `devenv shell -- cargo test --locked --test github_contract --test orchestration`, puis `devenv shell -- cargo test --locked`.

- Dans les contrats HTTP, une liste mixte paginée bloque la sélection, la fermeture du dernier bloqueur rétablit l’éligibilité et les issues non routées ne déclenchent aucune requête de dépendances.
- Une erreur, y compris sur une page suivante, invalide la lecture. Un `501` initial déclenche la compatibilité décrite dans le [contrat](contracts/github-dependencies.md) et un `404` laisse la décision de dispatch en attente jusqu’à une lecture réussie.
- Dans les tests d’orchestration, vérifier l’attente, le lancement automatique après fermeture, le rendu des références dans le prompt et le retrait d’une tentative devenue inéligible.
