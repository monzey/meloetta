# Arrêt progressif pour les redémarrages de maintenance

**Ticket** : GH-97 · **Date** : 2026-12-13

## Scénarios et tests

### US1 — Demander un arrêt progressif depuis le système (P1)

L’opérateur demande l’arrêt avant une mise à jour et laisse les agents achever
leur tour en cours. La commande fonctionne avec ou sans tableau de bord.

1. Au repos, le service sauvegarde son état et quitte avec le code 0 sans attendre
   le prochain cycle de planification.
2. En activité, chaque tentative peut terminer son tour en cours. Aucun nouveau
   ticket, aucune relance et aucun tour supplémentaire ne sont lancés. Après la
   dernière tentative, le service sauvegarde son état et quitte avec le code 0.

### US2 — Gérer une tentative bloquée ou retirée (P1)

Pendant l’arrêt progressif, l’opérateur conserve la possibilité de forcer l’arrêt.
Les règles habituelles traitent les tentatives bloquées et les tickets retirés.

1. Une tentative qui dépasse son délai d’inactivité est interrompue et sa relance
   est conservée.
2. Un ticket actif devenu inéligible est réconcilié selon les règles normales,
   y compris le nettoyage si son état est terminal.
3. Une demande d’arrêt immédiat pendant l’arrêt progressif annule les tentatives
   restantes et conserve leur état de reprise.

### US3 — Demander et suivre l’arrêt via le tableau de bord (P2)

1. Une commande valide de même origine locale reçoit un accusé de réception avec
   le nombre de tentatives actives, y compris si ce nombre vaut zéro.
2. Les demandes d’une autre origine, les méthodes non autorisées et les corps
   inattendus sont rejetés.
3. Les instantanés et les événements d’état signalent l’arrêt progressif tout en
   conservant le format des champs existants.

### Cas limites

- Une demande répétée reste valide sans modifier la transition en cours.
- Les relances échues et les suivis de CI restent disponibles au redémarrage.
- Les résultats des tentatives sont classés et sauvegardés comme d’habitude.

## Exigences

- **FR-001** — L’opérateur peut demander un arrêt progressif sans tableau de
  bord. Les demandes répétées n’entraînent qu’une seule transition.
- **FR-002** — Pendant l’arrêt progressif, l’orchestrateur suspend les nouveaux
  lancements et les relances, et préserve les relances et suivis de CI.
- **FR-003** — Les tentatives déjà prises en charge peuvent terminer leur tour en
  cours. Aucun tour de continuation supplémentaire n’est autorisé.
- **FR-004** — Les réconciliations et les délais d’inactivité continuent à
  s’appliquer aux tentatives actives.
- **FR-005** — L’arrêt immédiat reste disponible pendant l’arrêt progressif et
  conserve la reprise des tentatives interrompues.
- **FR-006** — Dès la fin de la dernière tentative, le service sauvegarde la
  reprise et l’observabilité puis quitte avec le code 0.
- **FR-007** — L’interface locale optionnelle confirme l’arrêt progressif et
  renvoie le nombre de tentatives actives. Elle applique les protections des
  autres commandes du tableau de bord.
- **FR-008** — L’état global diffusé expose l’arrêt progressif par ajout de champ.
  Le journal signale la demande et l’achèvement. Le guide d’exploitation et le
  contrat du tableau de bord décrivent la commande.

### Entités

- **Mode d’arrêt progressif** — État transitoire qui suspend le lancement du
  travail. Le service redémarre avec la planification habituelle.
- **Tentatives et relances** — Tentatives encore suivies, relances et suivis de CI
  à restituer via l’état de reprise existant.

## Critères de réussite

- **SC-001** — Au repos, une demande valide entraîne une sortie au code 0 sans
  attendre le prochain cycle de planification.
- **SC-002** — Avec plusieurs tentatives actives, aucun lancement ni tour
  supplémentaire ne survient, même si une relance arrive à échéance.
- **SC-003** — En cas d’inactivité, de retrait de ticket ou d’arrêt immédiat,
  chaque tentative restante est traitée par le chemin d’arrêt prévu.
- **SC-004** — La commande locale, l’état diffusé et les journaux permettent de
  constater la transition et son achèvement.

## Hypothèses et conformité Symphony

- L’opérateur choisit quand arrêter et redémarrer le service (§14.4 de
  [SPEC.md](../../SPEC.md)).
- L’orchestrateur arbitre les lancements et la reprise (§7, §8.4).
- Le tableau de bord constitue une extension optionnelle (§13.7 et §13.7.2).
- L’arrêt progressif ne modifie aucun paramètre permanent.
