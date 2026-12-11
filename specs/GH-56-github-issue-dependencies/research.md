# Recherche — GH-56

## Pagination et débit

- **Décision** — Utiliser la route GitHub native `dependencies/blocked_by`, paginée via `Link`, avec le même client et la même temporisation que les autres lectures du tracker.
- **Motif** — Le contrat REST fournit directement l’identité et l’état de chaque bloqueur. Limiter les lectures aux issues actives ayant tous les labels réduit le coût d’un cycle. Une réponse partielle relève du contrat d’échec atomique de Symfony §11.1. [Référence GitHub](https://docs.github.com/en/rest/issues/issue-dependencies)
- **Autres options étudiées** — Une requête par bloqueur augmenterait le volume réseau. Un cache entre cycles pourrait retarder la fermeture ou l’apparition d’un bloqueur.

## Compatibilité des instances et identité

- **Décision** — Seul un `501` à l’entrée de la lecture signale une route non implémentée. Un `404` reste une erreur ambiguë. Utiliser l’ID numérique GitHub du bloqueur et qualifier l’identifiant lisible par son dépôt lorsqu’il diffère du dépôt configuré.
- **Motif** — GitHub documente `404` comme ressource introuvable. Un code `501` ultérieur ne valide pas les pages déjà lues. L’ID d’issue évite les collisions entre numéros de dépôts distincts.
- **Autres options étudiées** — Considérer tout `404` comme une absence de bloqueur masquerait une ressource inaccessible. Exiger une configuration de compatibilité supplémentaire dépasserait le besoin actuel.

## Routage et rendu

- **Décision** — Fournir au tracker les labels et états effectifs à chaque lecture via un contexte de routage générique. Utiliser les règles existantes du cœur pour consommer `dispatchable` et le rendu existant pour transmettre `blocked_by`.
- **Motif** — Les lectures de sélection, de réconciliation et de relance doivent appliquer la même normalisation. Le rechargement des labels prend effet sans recréer le client et préserve le délai de quota.
- **Autres options étudiées** — Capturer les labels au constructeur imposerait de recréer le client lors de leur modification ou de synchroniser deux configurations. Interpréter le graphe dans le cœur violerait la Constitution IV.
