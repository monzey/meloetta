# Recherche — Migration du tableau de bord

| Décision | Motif | Autre option évaluée |
| --- | --- | --- |
| Solid 1.9.12 et vite-plugin-solid 2.11.12 | Les versions sont disponibles dans le cache npm local. Le plugin prend en charge Vite 8 et corrige la détection des dépendances JSX de Rolldown. | Changer de version majeure de Vite élargirait le périmètre. |
| Store avec `reconcile` sur `issue_id` et listes `For` | La réconciliation conserve les nœuds et leurs interactions pour les tickets présents dans plusieurs instantanés. | Remplacer la liste par celle de chaque instantané remonterait les cartes dont les objets ont tous été désérialisés de nouveau. |
| `onMount` et `onCleanup` | Le flux et le minuteur démarrent au montage et sont fermés au démontage. | Un effet dépendant des données recréerait la connexion en cours d’utilisation. |
| `details` et `summary` | Le navigateur expose l’état développé et les interactions clavier. Le style existant du déclencheur s’applique à `summary`. | Ark UI Solid apporterait une dépendance pour une interaction couverte par HTML. |

Sources — [versions du plugin Vite](https://github.com/solidjs/solid-vite-plugin/blob/main/CHANGELOG.md), [réconciliation du store](https://docs.solidjs.com/reference/store-utilities/reconcile), [nettoyage Solid](https://docs.solidjs.com/reference/lifecycle/on-cleanup).
