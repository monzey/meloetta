# Validation — Tableau de bord Solid

Depuis la racine du dépôt, avec Node 22 et Rust via `devenv shell` si disponible :

```sh
npm --prefix dashboard ci
npm --prefix dashboard test
npm --prefix dashboard run build
cargo test --locked
nix build
./result/bin/meloetta --help
```

Le build Vite produit `dashboard/dist/index.html` et ses ressources JavaScript et CSS. Lancer Cargo après Vite permet au test `built_dashboard_and_assets_are_served_on_the_api_origin` de vérifier les ressources embarquées.

Avec le frontend compilé et les routes simulées ou le service local, vérifier ces scénarios :

1. Ouvrir la page avec une réponse HTTP d’état retardée, puis envoyer un événement d’état. Vérifier le chargement, l’instantané initial, le statut en direct, les compteurs globaux, par agent et par tentative active (y compris les compteurs partiels et absents) ainsi que leur évolution sur deux ticks.
2. Interrompre le flux puis envoyer un nouvel instantané. Vérifier l’annonce de reconnexion, le maintien des dernières données, la reprise du direct et les messages des listes devenues vides.
3. Afficher des tentatives et des résultats avec PR, informations de CI et motif de quota. Vérifier les liens et les régions nommées. Ouvrir le commit au clavier, mettre à jour le ticket et vérifier que le détail reste ouvert et affiche le nouveau commit.
