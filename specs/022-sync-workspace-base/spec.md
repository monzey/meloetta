# Synchroniser la base des nouvelles copies de travail

**Branche** : `meloetta/GH-54`
**Créée le** : 2026-12-11
**Statut** : prête pour la planification
**Périmètre Symphony** : SPEC.md §9.2, §9.3, §9.5 et §15.3

## Scénarios et tests

### US1 — Démarrer depuis la base publiée (P1)

Après une fusion sur GitHub, une nouvelle copie de ticket contient les changements fusionnés même si le clone de l’opérateur est en retard.

1. Un dépôt distant contient un commit absent de `workspace.source`. Avec la publication configurée, `after_create`, `before_run` et l’agent voient le commit de la branche distante configurée dans une copie propre.
2. Le clone source conserve sa révision, ses références, sa configuration et ses fichiers. Le jeton de publication reste côté hôte et n’apparaît ni dans la copie, ni dans les journaux, ni dans l’environnement des hooks et de l’agent.

### US2 — Conserver le travail à la reprise (P1)

1. Une copie existante contient des commits locaux et des fichiers modifiés ou non suivis. Une tentative ultérieure retrouve le même état, même si la base distante est indisponible ou a avancé.
2. Sans publication, une nouvelle copie utilise le commit courant de `workspace.source`.

### US3 — Reprendre après une indisponibilité distante (P1)

1. La récupération échoue. La tentative signale une erreur temporaire associée au ticket. Elle ne laisse aucune copie utilisable et ne lance ni hook ni agent.
2. Quand la base redevient disponible, la relance planifiée par le délai habituel initialise la copie au commit distant disponible à ce moment.

### Cas limites

- La branche distante peut contenir un slash ou ignorer le commit courant de la source après une réécriture de son historique.
- Une interruption pendant la récupération suit le traitement habituel des annulations. La tentative suivante peut recréer la copie.
- Une relance qui doit encore créer sa copie applique la configuration de publication en vigueur au moment de la relance.
- Une branche absente ou inaccessible empêche le démarrage de la tentative. La politique de relance et d’éligibilité existante s’applique.

## Exigences

- **FR-001** — Initialiser chaque nouvelle copie avec la révision de `refs/heads/<base>` récupérée sur le dépôt de publication. Les hooks voient le contenu de cette révision.
- **FR-002** — Limiter la récupération authentifiée à l’hôte. Préserver le dépôt source. Exclure le jeton des arguments Git, de la configuration persistante, des logs, des hooks et de l’agent.
- **FR-003** — Réutiliser les copies existantes sans récupération initiale ni modification de leurs commits ou fichiers.
- **FR-004** — Garder le comportement de création depuis la source locale lorsque la publication est désactivée.
- **FR-005** — En cas d’échec de la synchronisation initiale, signaler `workspace_base_sync_failed` avec l’identifiant interne et public du ticket. Appliquer le backoff existant. Éliminer la copie provisoire et empêcher l’exécution des hooks et de l’agent pour cette tentative.
- **FR-006** — Décrire l’origine du commit initial dans README.md et dans le commentaire de `workspace.source` du workflow.

## Critères de réussite

- **SC-001** — Dans le scénario d’avance distante, les deux hooks de préparation et l’agent obtiennent le même SHA que la branche distante. Le SHA source et son état restent identiques.
- **SC-002** — Toute reprise conserve le SHA et les modifications locales. Une création sans publication obtient le SHA de la source.
- **SC-003** — Après un échec distant, aucun hook ni agent ne démarre et une relance peut créer la copie après le délai prévu.
- **SC-004** — Un jeton de test ne figure dans aucun argument Git, fichier Git, journal, hook ou environnement d’agent inspecté.

## Hypothèses

Le clone local reste la source de clonage. Sa disponibilité et son commit courant restent requis. La branche locale de la nouvelle copie peut être positionnée sur une révision distante qui ne descend pas de son commit d’origine.
