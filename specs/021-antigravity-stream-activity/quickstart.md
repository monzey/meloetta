# Vérifier GH-49

Depuis la copie du ticket, entrez dans `devenv shell` puis lancez les contrôles.

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked --test antigravity_contract
cargo test --locked
```

Les scénarios de contrat simulent les trames réelles et contrôlent les événements
transmis au tableau de bord sans authentification ni exécutable Antigravity. Ils
vérifient l’ordre aperçu, message terminé puis compte rendu final, et l’absence de
métadonnées privées dans les étapes normalisées.
