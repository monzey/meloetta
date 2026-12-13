# Vérifier la livraison GH-83

1. Depuis le [README](../../README.md), ouvrir le profil GitHub et les références
   de la posture de sécurité. Vérifier les destinations et les ancres locales.
2. Comparer les chaînes du profil avec `src/adapters/github.rs` et les erreurs
   GitHub de `src/workflow.rs`. Vérifier les schémas et résultats des outils
   dans `src/adapters/github/publish.rs` et son sous-module de revue.
3. Vérifier la correspondance entre le README et les adaptateurs des agents,
   puis les entrées d’extension dans `SPEC.md`.
4. Exécuter dans devenv si disponible, depuis la racine du dépôt.

   ```sh
   cargo test --locked --lib --bins \
     --test antigravity_contract --test codex_contract --test grok_contract \
     --test orchestration --test speckit --test workflow --test workspace
   ```

5. Vérifier `git diff --check`. Le job `test` de `.github/workflows/nix.yml`
   exécute la suite complète, y compris `github_contract`.
