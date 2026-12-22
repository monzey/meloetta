# Actions
Push v* hors suppression ou dispatch avec tag facultatif (par défaut le tag
sélectionné). BONSLY_BUMP_TOKEN lit Meloetta et écrit contenu et PR de Bonsly.
La référence devient `refs/tags/<tag>`. Sortie vers monzey/bonsly master limitée
à nixos/flake.nix et nixos/flake.lock. Tout échec de résolution ou de contrôle
interrompt la publication.
