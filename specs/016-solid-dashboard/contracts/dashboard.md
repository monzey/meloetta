# Contrat — Tableau de bord Solid

Le [contrat HTTP/SSE](../../011-live-dashboard/contracts/dashboard.md) s’applique. `GET /` fournit le document Vite compilé. `GET /assets/{name}` fournit les fichiers JavaScript et CSS embarqués référencés par le document.

Le rendu charge `GET /api/v1/state` puis ouvre `GET /api/v1/events`. L’arrivée d’un événement `state` remplace les données affichées. Le tableau de bord annonce l’état de la connexion dans une région de statut.

Chaque section est nommée par son titre. Les résultats publiés proposent un détail « Commit de la PR » fermé par défaut, activable au clavier et conservé lors de la mise à jour du même ticket.
