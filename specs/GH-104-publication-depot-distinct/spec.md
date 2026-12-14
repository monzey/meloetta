# Spécification — Publier dans un dépôt distinct du tracker

**Ticket** GH-104

**Périmètre Symphony** [§7.4, §9.3, §9.5, §11.5 et §17.4](../../SPEC.md)

## Scénarios et tests

### US1 — Publier dans le dépôt du projet (P1)

L’opérateur centralise les issues dans Arceus et configure le workflow portant le label `repo:rotom` avec le clone local de Rotom et le dépôt de publication Rotom.

1. Un ticket Arceus routé vers Rotom initialise sa nouvelle copie sur la branche de base de Rotom. La publication crée une PR dans Rotom, avec l’URL complète de l’issue Arceus. Le prompt livré désigne l’issue Arceus si la PR doit la fermer à la fusion.
2. Une mise à jour réutilise la même PR. Le tracker Arceus conserve la lecture des issues et dépendances ainsi que les écritures de blocage. Les labels de routage continuent de sélectionner les tickets du workflow.
3. Un workflow existant qui omet le dépôt de publication conserve sa destination, sa branche de ticket et ses PR existantes.

### US2 — Suivre et reprendre une revue après interruption (P1)

Le mainteneur veut retrouver la même PR si Meloetta redémarre pendant la CI ou pendant une reprise de conflit.

1. Avec une CI en attente sur une PR Rotom, redémarrer puis simuler la réussite du workflow pour le SHA publié. La PR Rotom passe en revue et le label de routage est retiré de l’issue Arceus.
2. Après la remise, un conflit confirmé remet la PR Rotom en brouillon, réactive le label Arceus et reprend la même copie avec la base de Rotom. Une nouvelle remise attend la CI du nouveau SHA.
3. Si la destination change entre deux tentatives ou au redémarrage, la revue issue de l’ancienne configuration ne peut pas modifier la nouvelle destination.

### US3 — Distinguer deux tickets portant le même numéro (P1)

Deux trackers peuvent envoyer des tickets de même numéro vers un dépôt commun.

1. Les deux tickets peuvent disposer de leur propre branche et PR dans le dépôt commun.
2. Une PR qui associe la branche attendue à une issue étrangère est écartée. Une tentative de réutilisation ne pousse aucun commit sur cette branche et ne modifie ni PR ni labels.

### Cas limites

- Une destination mal formée invalide le workflow.
- Une panne de synchronisation de la base conserve le traitement des erreurs et des reprises existant.
- Le passage d’une destination implicite à la même destination explicite conserve le suivi de revue.

## Exigences

- **FR-001** — Accepter `github_publish.repository`, facultatif et au format `owner/repo`, et utiliser le dépôt du tracker par défaut. `workspace.source` désigne toujours le clone local.
- **FR-002** — Synchroniser la base, pousser et créer ou mettre à jour la PR dans le dépôt de publication. Inscrire l’URL complète de l’issue du tracker dans la PR et cibler cette issue dans la consigne de fermeture à la fusion.
- **FR-003** — Lire les issues et leurs dépendances dans le tracker et y effectuer les écritures de routage et de blocage.
- **FR-004** — Lire les retours, vérifier la CI du commit publié, remettre et reprendre une PR conflictuelle dans la destination configurée. Conserver ce contexte après redémarrage et le revalider si la destination change.
- **FR-005** — Distinguer les tickets par leur dépôt d’origine et leur numéro lors de l’association d’une PR. Conserver la compatibilité des workflows et publications existants à dépôt unique.
- **FR-006** — Documenter la configuration et les permissions des accès pour chaque dépôt.

### Entités principales

- **Dépôt du tracker** — Origine du ticket et destination de ses écritures.
- **Dépôt de publication** — Destination de la branche, de la PR et de sa revue.
- **Contexte de revue** — Issue d’origine, destination, base, PR et révision suivies.

## Critères de réussite

- **SC-001** — Une publication et sa mise à jour produisent une seule PR Rotom vers la base configurée, avec le lien Arceus. Un blocage n’écrit que dans Arceus.
- **SC-002** — Après redémarrage, une réussite CI produit une seule remise sur le SHA suivi et retire le label Arceus. La reprise d’un conflit utilise la même PR et le nouveau SHA repasse par la CI.
- **SC-003** — Deux tickets homonymes de trackers différents peuvent produire deux PR distinctes. Une PR à l’origine incohérente entraîne zéro écriture lors de la tentative de réutilisation.
- **SC-004** — Sans champ supplémentaire, un workflow à dépôt unique continue de reprendre sa branche et sa PR.

## Hypothèses

Un workflow choisit une destination de publication commune à ses tickets. Des workflows distincts peuvent partager un tracker en s’appuyant sur leurs labels requis.
