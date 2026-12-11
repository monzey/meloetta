# Sessions concurrentes avec des limites par état

**Branche** — `GH-9`

**Création** — 2026-12-11

**Statut** — Validée pour la planification

**Demande** — [GH-9](https://github.com/monzey/meloetta/issues/9)

## Scénarios utilisateur et tests

### US1 — Lancer plusieurs tickets dans les limites configurées (P1)

L’opérateur règle le nombre total de sessions et peut plafonner les sessions d’un état donné.

**Test indépendant** — Proposer trois tickets distincts et une entrée dupliquée, puis remplir les
créneaux et terminer une session.

1. Un plafond global de deux permet deux sessions au même cycle. Le troisième ticket attend la
   libération d’un créneau. Le classement existant détermine l’ordre des admissions.
2. Un candidat bloqué par le plafond de son état laisse passer un candidat d’un autre état.
3. Une session passée dans un autre état actif compte pour son nouvel état dès la réconciliation.
   Une erreur de lecture conserve l’état précédemment connu.
4. Un ticket vu plusieurs fois conserve une seule tentative. Le tableau de bord présente chaque
   tentative en cours et cumule leurs durées.

### US2 — Arrêter ou relancer une session indépendamment (P2)

L’opérateur retire un ticket ou le laisse reprendre pendant que les autres sessions continuent.

**Test indépendant** — Retirer un ticket et faire échouer un autre pendant une session distincte.
Saturer les créneaux avant une échéance de relance puis libérer une place.

1. Le retrait déclenche l’arrêt et, pour un ticket terminal, le nettoyage après confirmation de
   l’arrêt. Les autres sessions continuent. L’arrêt du service attend toutes les tentatives.
2. Une relance à échéance relit son ticket. Si un plafond est atteint, elle est reprogrammée avec
   un motif de saturation. Elle reprend à une échéance ultérieure dans la copie du même ticket,
   lorsque les deux plafonds le permettent.
3. Un événement tardif d’une tentative terminée ne modifie pas une autre tentative.

### Cas limites

- La préparation, l’exécution et l’arrêt occupent un créneau global jusqu’à la fin effective.
  Les relances et le suivi de CI attendent hors des créneaux actifs.
- Une baisse de plafond ou un changement d’état peut placer les sessions en cours au-dessus
  d’une limite. Les admissions attendent que le compteur repasse sous cette limite.
- Après rechargement du workflow, les admissions utilisent les nouveaux plafonds.
- Si plusieurs clés valides désignent le même état après normalisation, le plafond le plus bas
  s’applique.

## Exigences

Conformité à [SPEC.md](../../SPEC.md) §5.3.5, §6, §7.4, §8.1 à §8.5, §13.7, §17.1, §17.4 et §17.6.

- **FR-001** Le plafond global accepte un entier strictement positif et vaut 10 par défaut.
  Un état utilise son plafond ou le plafond global en l’absence d’entrée valide. Les clés sont
  normalisées en retirant les espaces aux extrémités et en les passant en minuscules. Les entrées
  invalides sont ignorées.
- **FR-002** Les premiers lancements et les relances doivent disposer d’un créneau global et d’un
  créneau pour l’état du ticket. Les candidats sont examinés selon le classement existant.
  Une relance éligible sans créneau est reprogrammée avec un motif explicite.
- **FR-003** Les compteurs incluent toutes les tentatives en cours selon leur dernier état réconcilié,
  ou leur état au lancement avant la première réconciliation. Une erreur préserve l’état connu.
- **FR-004** Un ticket ne peut avoir qu’une tentative en cours ou une relance planifiée.
  Les événements sont rattachés à la tentative correspondante.
- **FR-005** La fin, l’arrêt et la relance d’un ticket visent la tentative concernée. L’arrêt du
  service annule et attend toutes les tentatives en cours.
- **FR-006** Le tableau de bord expose les tentatives actives et le détail de chaque ticket.
  Le tableau de bord et les journaux cumulent les durées des tentatives actives et terminées.

### Entités

- **Ticket** — Identité stable et état utilisé pour le routage et la limite par état.
- **Tentative** — Exécution liée à un ticket, identifiée individuellement jusqu’à sa fin.
- **Relance** — Réservation du ticket avec une échéance et un motif.

## Critères de succès

- **SC-001** Avec un plafond global de deux et trois tickets éligibles, deux sessions coexistent et
  le troisième ticket démarre après la fin d’une session.
- **SC-002** Pour un état plafonné à une session, un deuxième premier lancement ou une relance de
  cet état attend tandis qu’un autre état disposant de capacité peut admettre une session.
- **SC-003** Sur plusieurs cycles et lors d’une relance, chaque ticket conserve au plus une
  tentative. Retirer un ticket et relancer un autre laisse les sessions voisines intactes.

## Hypothèses

GitHub utilise les états `open` et `closed` dans le profil actuel. Les transitions entre états
actifs sont vérifiées avec un suivi de tickets de test. L’instance configurée par le workflow
versionné du dépôt utilise son plafond explicite de un.
