# Guide de validation — Fil d’activité en direct et détail Git

## Prérequis

- Environnement de développement (`devenv` ou outils `cargo`, `node` 22, `npm`, `git`, `bash`).
- Dépendances frontend installées : `npm --prefix dashboard ci`.

## Validation automatisée

1. **Tests frontend (SolidJS SSR + client live)** :
   ```sh
   npm --prefix dashboard test
   ```
   Vérifie :
   - l’affichage de `issue_title` sur toutes les cartes et de `current_activity` sur les cartes actives ;
   - le chargement et le rafraîchissement SSE de `GET /api/v1/{identifier}` ;
   - le rendu de la vue détail avec timeline, résumé de tour, PR/CI et aperçu Git (présent et absent).

2. **Construction du tableau de bord embarqué** :
   ```sh
   npm --prefix dashboard run build
   ```

3. **Tests Rust (adaptateurs, workspace Git, orchestrateur, dashboard)** :
   ```sh
   cargo test --locked
   ```
   (Dans un environnement sans socket TCP local autorisé, exécuter toutes les cibles sauf `--test github_contract` et consigner ce contrôle reporté.)

   Vérifie :
   - l’extraction d’étapes et de résumés dans Codex, Antigravity et Grok ;
   - le bornage à 50 étapes par ticket et la troncature/sanitisation des résumés ;
   - l’aperçu Git en lecture seule (branche, commits en avance, fichiers modifiés en chemins relatifs, `HEAD` détaché, copie absente ou nettoyée -> `null`) ;
   - les endpoints `/api/v1/state`, `/api/v1/events` et `/api/v1/{identifier}` et l’absence de fuite de secrets ou de payloads bruts.

## Validation manuelle locale

1. Lancer Meloetta avec `--port 8080` et ouvrir `http://127.0.0.1:8080`.
2. Vérifier que les cartes affichent le titre du ticket et que la carte active affiche l’action courante (`Commande · ...`, `Fichier · ...`, `Outil · ...`).
3. Ouvrir la vue détail d’un ticket (clic ou clavier) et vérifier l’en-tête, la timeline d’activité, le dernier compte rendu de fin de tour et l’aperçu Git (ou l’état indisponible si la copie n’existe pas).
4. Refermer la vue détail avec le bouton ou `Escape`.
