# Recette GH-16

## Doubles locaux

```sh
devenv shell -- cargo test --locked
devenv shell -- cargo fmt --all -- --check
```

Le faux app-server vérifie que Codex conserve `networkAccess: false`. Le faux transport GitHub vérifie qu’une validation réussie permet la publication du même SHA et que les refus ne produisent aucune écriture. Le faux tracker vérifie la suspension, le créneau libéré, le redémarrage et la reprise avec la copie conservée.

## Depuis l’hôte

Préparer la chaîne Rust et les dépendances Cargo hors ligne dans devenv, selon le [README](../../README.md#valider-un-commit-sur-lhôte). Depuis ce shell, essayer le lanceur isolé sur le HEAD de la copie du ticket. Utiliser les mêmes chemins que dans la configuration du service.

```sh
validation_dir="$HOME/.local/share/meloetta-validation"
workspace="/chemin/absolu/vers/la/copie/GH-16"
commit=$(git -C "$workspace" rev-parse --verify HEAD)
bash "$validation_dir/validate-meloetta.sh" "$(command -v bwrap)" "$PATH" \
  "$validation_dir/vendor" "$workspace" "$commit"
```

Le succès inclut les trois tests TCP de `tests/github_contract.rs`. Les diagnostics de lancement et les codes d’empêchement sont décrits dans le [contrat de validation](contracts/validation.md). Configurer ensuite le lanceur dans le workflow hôte détenu par l’opérateur.

Pour une recette de bout en bout, démarrer le service compilé avec ce workflow et router un ticket réel de recette sur le dépôt configuré. Le ticket doit produire un changement vérifiable. Relever le SHA dans `validation_succeeded`. Vérifier que `publication_ready` indique le même SHA et relever le lien de la PR. Vérifier que la PR cible `main`, porte ce SHA et que l’issue reste ouverte. Consigner le ticket, le SHA, le résultat de la suite et le lien renvoyé.

Pour vérifier l’empêchement sur un ticket de recette distinct, utiliser un lanceur approuvé qui rend 126. Vérifier `validation_blocked`, l’absence de publication et la conservation de la copie. Redémarrer avec le lanceur normal, vérifier que le ticket reste suspendu, puis utiliser `--resume`.

Si l’instance qui traite GH-16 applique encore l’ancienne restriction, lancer ces commandes depuis la copie GH-16 sur l’hôte où les sockets locaux sont permis.

```sh
devenv shell -- cargo fmt --all -- --check
devenv shell -- cargo test --locked
```

Le résultat attendu inclut les trois succès de `tests/github_contract.rs`. Pour la recette de publication, utiliser un service construit depuis la révision validée et un seul service traitant les tickets de recette.
