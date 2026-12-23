# GH-129 — Pulse Terminal
## Scénarios et validation
- US1 P1. À l’ouverture du hub, comparer six indicateurs puis ouvrir le workflow de son rang et revenir.
- US2 P1. En opérations, identifier les tentatives et relances puis filtrer et parcourir les résultats.
- US3 P1. Ouvrir un ticket, comparer les changements Git et la chronologie puis fermer au clavier.
- US4 P1. À 390 × 844, retrouver une tentative puis ouvrir un résultat au titre long.
## Exigences
- FR-1 Le hub présente les cartes en lignes, l’activité disponible et le drain en pied.
- FR-2 À 1440 × 900 la colonne de 350 px regroupe les mesures et les agents, les cinq colonnes de résultats restent alignées.
- FR-3 Le tiroir de 720 px répartit quatre mesures, distingue ajouts et suppressions sur 64 px et aligne les catégories sur 86 px minimum.
- FR-4 Sur mobile les cartes se suivent sur une colonne et le titre des résultats occupe le second étage.
- FR-5 Conserver actions, focus visible, contrastes de 4,5 et couleurs des quatre agents et des identifiants selon GH-129.
## Hypothèses et limites
Les données facultatives manquantes ne sont pas inventées. Symphony §13.4–13.7 conserve le statut facultatif du tableau et les règles de cumul.
## Critères de succès
SC-1 Les quatre écrans respectent les dimensions et l’ordre indiqués sans perte des actions ni débordement horizontal aux tailles de référence.
