# Plan — Migration du tableau de bord vers Solid

**Ticket** GH-38 · **Date** 2026-12-10 · [Spécification](spec.md)

## Résumé

Remplacer le rendu Svelte par Solid dans `dashboard/`, en conservant le client HTTP/SSE et les styles. Utiliser un panneau HTML natif pour le commit et réconcilier les nouveaux instantanés par identifiant de ticket.

## Contexte technique

- JavaScript JSX, Solid 1.x et `vite-plugin-solid` compatible avec Vite 8. Node 22 reste la version de référence dans devenv, Nix et GitHub Actions.
- Le store Solid contient l’instantané décrit dans le [modèle de données](data-model.md). Des signaux portent l’heure courante et l’état de connexion. Le composant gère le cycle de vie du transport et du minuteur.
- `npm test` exécute le test Node du flux (`live.test.js`) ainsi que le test de rendu SSR des métriques globales, par agent et actives (`metrics.test.js`). Une vérification ciblée du frontend compilé couvre la réactivité et le détail du commit. Les tests Cargo couvrent l’API et les ressources embarquées.
- Le paquet utilise `importNpmLock` pour préparer les dépendances avant le build isolé. Le nouveau composant se trouve dans `dashboard/src`, déjà inclus au paquet.

## Vérification de la constitution

| Principe | Application |
| --- | --- |
| I. Symphony | Le [contrat](contracts/dashboard.md) reprend le service d’observation des sections 13.7 à 13.7.2. |
| II. Rust | Cargo compile et teste le service et ses adaptateurs Rust. |
| III. devenv | L’environnement versionné contient déjà Rust et Node 22. |
| IV. Intégrations | Le frontend lit l’API publique de même origine. Le flux reste testable avec les doubles de `live.test.js`. |
| V. Validation | Vérifier les scénarios de connexion, les mises à jour, les interactions et le service des fichiers compilés selon le [guide](quickstart.md). |

Solid remplace le moteur de rendu et le plugin Vite compile son JSX. Le panneau natif évite une dépendance d’interface supplémentaire. La vérification après conception couvre les cinq principes.

## Structure et phases

1. [Recherche](research.md) — confirmer la compatibilité des dépendances et la préservation des interactions.
2. Concevoir le [modèle](data-model.md), le [contrat](contracts/dashboard.md) et les [scénarios de validation](quickstart.md).
3. Mettre à jour `dashboard/package.json`, son verrou, `dashboard/vite.config.js`, `dashboard/src/main.js`, les composants `dashboard/src/App.jsx` et `dashboard/src/Metrics.jsx`, ainsi que `dashboard/src/metrics.test.js`.
4. Vérifier `build.rs`, `src/dashboard.rs`, `package.nix` et `.github/workflows/nix.yml` avec la sortie Vite. Mettre à jour la documentation du frontend.
