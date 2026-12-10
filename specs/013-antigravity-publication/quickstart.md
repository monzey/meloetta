# Validation — Publication depuis Antigravity

Exécuter `devenv shell -- cargo test --locked` après la construction du tableau de bord. Les tests de publication utilisent un dépôt Git local et un double de GitHub. La cible `github_contract` requiert les sockets locaux, notamment pour le test de la commande du faux Antigravity.

Sur un dépôt de test avec Antigravity authentifié, reprendre la [recette GH-26](../012-antigravity-cli/quickstart.md), activer `github_publish.base` et autoriser la commande indiquée dans le prompt. Demander une publication en brouillon après validation d’un commit. Vérifier le lien retourné, la base, le SHA et l’état brouillon. Redémarrer le service avec le ticket encore éligible et la même racine de copies, puis vérifier que le rejeu retourne le même lien. Pour le mode revue, activer aussi `github_publish.review` et vérifier que la remise attend la CI du SHA demandé.

## Résultat dans la copie GH-29

`devenv shell` ne démarre pas dans le bac à sable. Le répertoire d’exécution par défaut est inaccessible en écriture et, avec un répertoire local, l’évaluation de nixpkgs échoue faute de résolution de `github.com`. Le profil devenv déjà présent dans le magasin Nix a permis d’exécuter les contrôles ci-dessous.

- `npm --prefix dashboard test` et `npm --prefix dashboard run build` passent.
- `cargo test --locked --offline` atteint `github_contract`. Les cinq tests HTTP locaux échouent à l’ouverture du socket TCP et le test de la commande Antigravity échoue à l’ouverture du socket Unix. Le bac à sable renvoie `Operation not permitted` pour les deux familles de sockets.
- `cargo test --locked --offline --lib --bins --test antigravity_contract --test codex_contract --test orchestration --test workflow --test workspace` passe, avec 76 tests. `cargo test --locked --offline --doc`, `cargo fmt --all -- --check` et `git diff --check` passent également.
