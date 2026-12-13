# Valider la distribution Linux

## Depuis la copie de travail

Exécuter `actionlint .github/workflows/release.yml` et, dans devenv si disponible, la suite Cargo locale suivante.

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace \
  --test release_contract
```

Le test de contrat charge le workflow réel et vérifie les déclencheurs, la matrice native et les quatre fichiers remis à la commande de publication. Les tests d’intégration HTTP de `github_contract` sont exécutés dans `nix.yml`.

## Dans un dépôt GitHub de validation

Pousser un nouveau tag pour tester le premier déclenchement. Pour tester `workflow_dispatch`, désactiver temporairement le workflow dans le dépôt de validation, pousser un autre tag de test, puis réactiver le workflow et lui fournir ce tag.

Vérifier que les deux runners construisent le tableau de bord et le binaire, contrôlent l’ELF avec `readelf`, valident la somme et exécutent `--help` sur le binaire extrait. Vérifier les quatre fichiers pour chaque tag selon le [contrat de distribution](contracts/release-assets.md). Suivre la section d’installation du README sur chaque architecture. Pour vérifier le blocage de la publication, soumettre un tag manuel inexistant.
