# Spécification de fonctionnalité — Publier une pull request

**Ticket** GH-12
**Créée le** 2026-12-08
**Statut** Implémentée dans la copie GH-12

## Scénarios et validation

### US1 — Soumettre un commit validé à la revue (P1)

Le mainteneur veut recevoir une PR prête à relire une fois que le travail a passé les contrôles du workflow.

**Test indépendant** — Terminer un tour sans demande, puis demander explicitement la publication d'un commit validé.

1. Un tour se termine sans demande. Aucune branche ni PR n'est publiée.
2. Le workflow est activé, le cycle est complet et les contrôles passent. Codex demande la publication du commit. Le mainteneur reçoit une PR sur la base configurée, avec le lien vers l'issue et les contrôles. L'issue reste ouverte.

### US2 — Reprendre une publication partielle (P2)

Le mainteneur veut reprendre après une indisponibilité de GitHub tout en conservant le commit préparé.

**Test indépendant** — Faire échouer la création de PR après le push, rejouer la demande, puis la rejouer une fois la PR ouverte.

1. Le push a réussi et la création de PR a échoué. Codex reçoit l'étape en échec et le commit reste disponible dans la copie.
2. La demande rejouée utilise la même branche. Une seule PR ouverte correspond au ticket et sa réutilisation renvoie le même lien.
3. Si la branche avance vers un nouveau commit validé, la même PR présente les vérifications de ce commit. Si l'actualisation échoue, rejouer la demande termine l'actualisation.

### US3 — Contenir les écritures au dépôt et au ticket actifs (P3)

L'opérateur veut limiter la publication au périmètre configuré et utiliser des accès d'écriture dédiés.

**Test indépendant** — Présenter une demande qui tente de changer de destination et simuler une réponse GitHub qui ne correspond pas au dépôt ou à la branche de base configurés.

1. Toute tentative de changer le dépôt, la base ou la branche du ticket est rejetée avant une écriture.
2. L'accès de publication reste côté hôte et ne figure ni dans les échanges avec Codex ni dans les journaux.

### Cas limites

- Une installation sans configuration de publication continue le parcours de revue locale.
- La base configurée doit être extérieure à l'espace réservé aux branches des tickets, y compris au nom qui sert de racine à cet espace.
- Un commit absent ou différent du commit courant de la copie est refusé avec l'étape en cause.
- Une branche qui nécessiterait de réécrire l'historique est refusée. Une PR ouverte pour la branche dédiée vers une autre base entraîne un refus avant le push.
- Si la PR change de base pendant le push, la remise en revue échoue et sa description est préservée.
- Si la PR ne présente pas le commit validé après le push, l'adaptateur signale l'étape bloquée. Il conserve la description d'une PR réutilisée si l'écart est détecté à la relecture.
- Si l'adaptateur ne peut pas lire la description d'une PR réutilisée, il signale l'étape bloquée et préserve la description. Une description explicitement vide peut être renseignée.
- Après confirmation de la remise en revue, les demandes supplémentaires de la même tentative sont refusées avant toute nouvelle écriture.
- Une interruption de l'app-server après confirmation de la PR ne déclenche pas de nouvelle tentative de publication.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le workflow définit les conditions de publication et Codex doit émettre une demande explicite. La fin de tour seule ne publie rien.
- **FR-002** — La demande désigne le commit courant de la copie. L'hôte publie ce commit sur une branche stable propre au ticket dans le dépôt configuré.
- **FR-003** — La PR cible la base configurée, inclut le lien de l'issue et les vérifications du commit publié, et laisse l'issue ouverte. Le résultat fournit le lien de la PR à Codex.
- **FR-004** — Le service utilise des accès distincts pour lire les issues et publier. Les accès d'écriture restent côté hôte, hors des échanges Codex et des journaux.
- **FR-005** — L'hôte contrôle l'origine de la demande, le périmètre, l'identité du dépôt et la base avant toute écriture.
- **FR-006** — La reprise réutilise la branche et la PR ouverte correspondante. Chaque échec désigne l'étape bloquée et préserve le commit local.
- **FR-007** — L'orchestrateur reste responsable de la planification et du suivi. Le passage explicite en revue met fin à la tentative en cours.

### Entités principales

- **Destination de publication** — Dépôt configuré, branche de base et branche dérivée du ticket.
- **Demande de publication** — Commit vérifié, résumé du changement et résumé des contrôles, liés au ticket et à sa copie.
- **Résultat de publication** — Lien de revue ou étape bloquée.

## Critères de réussite

- **SC-001** — Une demande valide livre une PR avec la base, le commit, le lien du ticket et les vérifications attendus. Une PR qui pointe vers un autre commit ne confirme pas la remise. Un tour sans demande produit zéro écriture distante.
- **SC-002** — Les parcours nominaux, de reprise et de rejet s'exécutent avec des doubles locaux. Après reprise, le nombre de branches et de PR ouvertes dédiées au ticket est de un chacun.
- **SC-003** — Une destination hors périmètre à la validation initiale entraîne zéro écriture. Une PR dont le périmètre a changé au moment de la relecture reste intacte. Les échanges avec l'agent et les journaux ne contiennent aucun accès de publication.

## Hypothèses et conformité

- L'opérateur active la publication. Le dépôt des issues est aussi le dépôt de destination.
- Le passage en revue utilise une PR ouverte. Les changements de routage après revue relèvent du mainteneur.
- Symphony §§ 2.2, 3.2, 10.5, 11.5 définissent la répartition des responsabilités et l'outil hébergé. Les §§ 3.3, 13 et 17 s'appliquent aux accès, à l'observabilité et à la validation.
