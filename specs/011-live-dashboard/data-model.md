# Modèle — Tableau de bord local en direct

- **Ticket observé** — Identifiant, ID et liens HTTP(S) publics, dernier événement et dernier résultat. Le résultat reste visible lorsqu’une nouvelle tentative démarre.
- **Événement** — Code interne, date UTC, motif éventuel sous forme de code statique.
- **Tentative** — Ticket, numéro de tentative, nombre de tours, heure de début, jetons de session et phase.
- **Relance** — Ticket, numéro, échéance, délai restant et motif statique. Le délai a un minimum de zéro.
- **Publication** — Lien PR et SHA validé, indication de remise à effectuer, observation CI facultative. Une observation est associée au SHA et contient son état normalisé et sa date UTC. Un nouveau SHA invalide l’observation précédente.
- **Instantané** — Date UTC, tentatives actives, relances, tickets connus, totaux de jetons et durée cumulée augmentée de la durée active.
