# Vérifier GH-46

Depuis la racine du dépôt avec devenv et les dépendances Cargo disponibles, exécuter les tests ciblés puis l’ensemble de la suite.

```sh
devenv shell -- cargo test --locked --lib adapters::github::publish
devenv shell -- cargo test --locked
```

- Vérifier que les tests créent et actualisent la même PR, que le titre seul peut être corrigé et que le rejeu est sans réécriture.
- Vérifier que le mode historique garde ses deux sections et que les champs invalides échouent sans push ni appel GitHub.
- Vérifier que le bloc conserve le SHA et son statut malgré les commentaires saisis et que le suivi et la remise fonctionnent avec les notes entourant le bloc.
- Vérifier que le workflow renvoie au modèle et que le contrat documente les deux formes.

Si le bac à sable refuse l’ouverture du socket TCP de `github_contract`, relancer toutes les autres cibles Cargo et consigner ce test pour la CI.
