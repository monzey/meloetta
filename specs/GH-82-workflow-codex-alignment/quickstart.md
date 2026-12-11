# Guide de validation rapide — GH-82

## Prérequis

- Environnement Rust / Cargo disponible (via `devenv` ou toolchain du dépôt).
- Ne pas exécuter la cible `github_contract` localement (elle utilise des sockets locaux et tourne dans le job `test` de `.github/workflows/nix.yml`).

## Scénarios de validation

1. **Parsing et validation `WORKFLOW.md`** :
   ```sh
   cargo test --locked --test workflow
   ```
   Vérifie :
   - l’acceptation des clés top-level inconnues (`worker`, extensions futures) et des clés additionnelles préservées dans `tracker.provider` ;
   - le rejet des clés inconnues ou types invalides dans les sections connues et sur `tracker.provider.{repository,token}` ;
   - les défauts `None` de `codex.approval_policy`, `codex.thread_sandbox`, `codex.turn_sandbox_policy` ;
   - l’acceptation des surcharges Codex valides (chaînes et objets structurés) et le rejet des formes invalides.

2. **Protocole Codex et rechargement à chaud** :
   ```sh
   cargo test --locked --test codex_contract
   ```
   Vérifie :
   - la transmission des défauts durcis dans `thread/start` et `turn/start` (y compris `<cwd>/.git` dans `writableRoots` avec `github_publish` actif) ;
   - la transmission des surcharges valides (`approval_policy`, `thread_sandbox`, `turn_sandbox_policy`) sur le premier tour et les tours de continuation ;
   - le rechargement à chaud de `WORKFLOW.md` appliquant les nouvelles politiques Codex (et le retour aux défauts) à la tentative suivante, ainsi que la conservation de la dernière configuration valide après une édition invalide.

3. **Suite Cargo locale complète sans socket** :
   ```sh
   cargo test --locked --lib --bins \
     --test antigravity_contract --test codex_contract --test grok_contract \
     --test orchestration --test speckit --test workflow --test workspace
   ```
   Vérifie l’absence de régression sur la bibliothèque, le binaire (y compris les tests de publication Codex dans `src/adapters/github/publish/tests.rs`) et l’ensemble des cibles d’intégration sans socket.

4. **Vérification documentaire** :
   - Confirmer que `README.md` et `SPEC.md` documentent `codex.approval_policy`, `codex.thread_sandbox`, `codex.turn_sandbox_policy`, leurs défauts durcis, la tolérance aux clés inconnues et les choix volontaires du profil Meloetta.
