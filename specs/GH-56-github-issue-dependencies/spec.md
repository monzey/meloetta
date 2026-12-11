# Spécification — Respecter les dépendances GitHub (GH-56)

**Branche** `meloetta/GH-56` · **Date** 2026-12-11

Une personne peut appliquer les labels de routage à plusieurs issues liées. Meloetta attend la fermeture des prérequis avant de lancer leurs dépendants.

## Scénarios et tests

### US1 — Attendre les prérequis (P1)

Une issue avec des bloqueurs ouverts attend même si un créneau est disponible. Un mélange de bloqueurs terminés et actifs produit la même attente, y compris si un bloqueur appartient à un autre dépôt. Dès la fermeture du dernier bloqueur, le premier cycle réussi rend l’issue éligible sans nouvelle action. Une issue sans bloqueur suit le parcours habituel.

**Test indépendant** — Présenter une issue routée avec des bloqueurs mixtes, fermer le dernier bloqueur et vérifier le lancement au cycle suivant. Ajouter un nouveau bloqueur actif pendant une tentative et vérifier l’arrêt selon la réconciliation existante, avec conservation de la copie de travail.

### US2 — Gérer une lecture indisponible (P1)

L’opérateur garde des décisions de routage fiables lorsque la lecture des prérequis échoue ou atteint la limite de débit. Le cycle de sélection échoue intégralement et une lecture ultérieure peut rétablir l’éligibilité. Une instance qui indique explicitement que la fonctionnalité est indisponible conserve le routage historique selon le contrat documenté.

**Test indépendant** — Simuler un échec au cours de la lecture, puis une lecture réussie. Vérifier l’absence de lancement pendant l’échec, le respect du délai indiqué par le tracker et le comportement de compatibilité convenu.

### US3 — Voir les bloqueurs dans le prompt (P2)

L’auteur d’un workflow peut itérer sur les bloqueurs normalisés dans le prompt et consulter leurs références, y compris après leur fermeture.

**Test indépendant** — Rendre le prompt d’une tentative autorisée et vérifier les valeurs `id`, `identifier` et `state` d’un prérequis terminé.

### Cas limites

- L’état des bloqueurs est comparé aux états terminaux configurés sans tenir compte de la casse.
- Les références restent distinctes quand deux dépôts utilisent le même numéro d’issue.
- La sélection parcourt toutes les pages. Une erreur sur une page suivante ne valide pas une liste partielle.
- Les tickets hors routage et les tickets terminaux destinés au nettoyage ne nécessitent aucune lecture de dépendances.

## Exigences

- **FR-001** Lire toutes les dépendances pour les issues actives portant tous les labels requis, à la sélection et à l’actualisation. Réévaluer le routage avec les labels actuellement configurés.
- **FR-002** Fournir une référence normalisée par bloqueur, avec identité stable, identifiant lisible et état. Autoriser le dispatch uniquement si la liste est vide ou si tous les états sont terminaux.
- **FR-003** Propager les erreurs de lecture, dont le dépassement de débit, et appliquer la politique de reprise existante. Documenter les statuts qui signalent une fonctionnalité indisponible et conserver l’échec en cas de réponse ambiguë.
- **FR-004** Laisser les règles génériques de sélection, de relance et de réconciliation appliquer l’éligibilité calculée par le tracker.
- **FR-005** Fournir la liste des références au prompt via `issue.blocked_by` et documenter le comportement pour l’opérateur.

### Entités

- **Ticket** — Issue candidate, état, labels, liste de bloqueurs et éligibilité calculée par le tracker.
- **Bloqueur** — Référence d’une issue prérequise dans le même dépôt ou dans un autre dépôt, avec son identité et son état courant.

## Critères de réussite

- **SC-001** Zéro lancement pendant qu’au moins un bloqueur est actif, puis éligibilité dès le premier cycle réussi après sa fermeture. Une tentative qui acquiert un bloqueur actif suit la réconciliation habituelle.
- **SC-002** Zéro lecture de dépendances des issues sans tous les labels requis ou en état terminal.
- **SC-003** Zéro lancement fondé sur une liste de bloqueurs partielle, et le prompt restitue tous les bloqueurs connus d’une issue autorisée.

## Hypothèses et conformité Symphony

- Le jeton de lecture permet de consulter les prérequis exposés par GitHub. Les états terminaux sont ceux du workflow et GitHub impose `closed` dans le profil actuel.
- Les dépendances natives constituent la source de référence. Une fermeture permet de reprendre la sélection suivant les règles habituelles de créneaux et de claims.
- Sections couvertes de [SPEC.md](../../SPEC.md) §4.1.1, §5.4, §8.2, §8.4–8.5, §11.1–11.4, §12.2, §17.3 et §17.4.
