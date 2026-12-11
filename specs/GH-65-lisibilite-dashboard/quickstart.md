# Validation GH-65

Depuis la racine, dans `devenv shell` si disponible, avec les dépendances npm du verrou installées.

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

La suite complète est exécutée par `.github/workflows/nix.yml`.

Vérifier sur un instantané représentatif et un détail de ticket, sur grand écran puis à 320 px.

1. Lire les cinq compteurs de synthèse et comparer les parts de consommation. Contrôler que les légendes identifient les deux segments d’usage.
2. Survoler un compteur compact, une durée et un événement pour vérifier les valeurs complètes. Vérifier les libellés de connexion en direct et en reconnexion.
3. Déplier un ticket, atteindre les liens et la fermeture au clavier. Vérifier l’activité, le compte rendu, la timeline et le détail Git. Pour un fichier à 42 ajouts et 8 suppressions, les deux segments doivent occuper 84 % et 16 % de la barre.
4. Activer la préférence de réduction des animations. Le libellé et la pastille en direct restent visibles et la pastille devient fixe.
