# Spécification GH-77 — Logs d’échec CI pour la revue GitHub

**Statut** — Prête pour la planification

Un agent isolé du réseau doit pouvoir identifier les tests ou commandes en échec sur la PR du ticket dès sa reprise. L’hôte récupère le diagnostic avec les accès GitHub existants. La fonctionnalité applique [Symphony §15.3](../../SPEC.md#153-secret-handling) et s’inscrit dans le [contrat de revue GitHub](../007-resume-pull-review/contracts/github-review.md).

## Scénarios utilisateur et tests

### US1 — Diagnostiquer l’échec du commit courant (P1)

**Test indépendant** — Demander les retours avec un run courant en échec et des jobs de conclusions différentes. Vérifier la priorité des échecs et lire la dernière erreur, le nom du job, son étape et son lien.

1. Quand le dernier run du workflow requis pour le SHA de la PR a échoué, l’agent reçoit son statut, son lien, les jobs en échec et leurs extraits disponibles.
2. Si un run plus récent est en cours ou réussi, ou si le run concerne un autre SHA ou une autre PR, aucun log de cet échec n’est récupéré.

### US2 — Conserver les informations de revue si les logs sont indisponibles (P2)

**Test indépendant** — Refuser le téléchargement d’un log ou dépasser la limite de taille. Vérifier que les commentaires et la liste des jobs restent lisibles.

1. Si un log est expiré, inaccessible, trop volumineux, illisible ou trop lent, le job reste présent et son log est indiqué comme indisponible.
2. Si GitHub ne fournit pas la liste des jobs ou le statut CI, l’agent reçoit le reste des informations de revue et l’indication d’indisponibilité correspondante.

### Cas limites

- Des jobs annulés ou expirés peuvent accompagner les échecs. Les échecs explicites restent prioritaires.
- Le texte peut contenir des caractères de terminal, des secrets hôte ou des lignes très longues.
- Lors d’une relance du workflow, seuls les jobs de la dernière exécution du run sélectionné sont pertinents.

## Exigences

- **FR-001** Le diagnostic doit se limiter au dernier run du workflow configuré associé à la PR suivie et à son SHA courant.
- **FR-002** Pour un run en échec, la réponse doit fournir au plus trois jobs parmi les conclusions `failure`, `timed_out` et `cancelled`, en priorisant `failure`. Chaque job doit avoir un nom, une conclusion, un lien et le nom de l’étape en échec si disponible.
- **FR-003** La réponse doit fournir la fin de chaque log disponible en respectant les limites de téléchargement et de restitution. Elle doit signaler les extraits tronqués.
- **FR-004** La réponse doit retirer les séquences terminal et masquer les valeurs secrètes configurées côté Meloetta avant la restitution du diagnostic. Le stockage de logs doit recevoir une requête sans identifiants GitHub.
- **FR-005** Chaque indisponibilité du diagnostic doit préserver les informations de revue déjà récupérées et, lorsqu’un seul log est indisponible, les autres jobs et extraits.
- **FR-006** Le contrat de revue et le guide de configuration doivent décrire le diagnostic et sa permission GitHub.

### Entités

- **Run CI** — Statut et lien du workflow requis pour la PR et son SHA.
- **Job en échec** — Nom, conclusion, étape éventuelle, lien et état du log.
- **Extrait** — Dernières lignes nettoyées du log, avec indication de troncature.

## Critères de réussite

- **SC-001** Une réponse avec diagnostic contient au plus trois jobs, 40 lignes et 4 Kio de texte par extrait, soit au plus 12 Kio d’extraits au total.
- **SC-002** Le service conserve au plus 2 Mio de log brut par job et interrompt la lecture dès que le dépassement est constaté.
- **SC-003** En cas de refus, d’expiration ou d’échec de téléchargement, la PR, ses commentaires et les jobs déjà trouvés restent disponibles.
- **SC-004** Les tests avec des secrets et des couleurs de terminal restituent un diagnostic nettoyé et le stockage ne reçoit aucun en-tête d’autorisation GitHub.

## Hypothèses

- Les extraits sont destinés à la reprise de l’agent pendant la revue. Les règles de suivi et de remise continuent de s’appliquer.
- La récupération des jobs et des logs utilise la permission `actions: read` du jeton de publication.
