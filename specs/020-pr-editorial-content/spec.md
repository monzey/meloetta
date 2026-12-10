# Spécification — Contenu éditorial des demandes de revue

**Ticket** GH-46 · **Date** 2026-12-10 · **Statut** Prête pour la planification

La politique de rédaction appartient au workflow du dépôt, conformément à [Symphony](../../SPEC.md) §1, §2.1 et §2.2. L’agent rédige la demande de revue. La publication continue d’attester la révision examinée et de suivre son passage en revue.

## Scénarios utilisateurs et tests

### US1 — Publier une demande de revue selon le modèle du dépôt (P1)

L’agent fournit un titre descriptif et une description structurée afin que les relecteurs comprennent le changement et les contrôles exécutés.

**Test indépendant** — Publier avec un titre et une description, puis republier sur la même branche après une révision.

1. À la création, le titre et les sections fournis apparaissent dans la demande.
2. À la révision, le titre fourni et le contenu géré sont actualisés sur la même demande. Les notes ajoutées avant et après le contenu géré sont conservées.
3. Les délimiteurs saisis dans la description restent du texte éditorial. Le suivi et la remise reconnaissent la révision publiée.

### US2 — Conserver la compatibilité des publications existantes (P2)

Un agent qui transmet le résumé et les vérifications historiques peut toujours publier.

**Test indépendant** — Publier avec les deux champs historiques, puis republier après un renommage humain du titre.

1. À la création, la description contient les sections Résumé et Vérifications. Le titre par défaut associe l’identifiant au titre du ticket.
2. Lors d’une réutilisation sans titre explicite, le titre existant est conservé.
3. Une demande vide, ambiguë ou contenant un champ éditorial invalide est refusée avant le push ou un appel GitHub, avec un diagnostic exploitable.

### Cas limites

- Le titre du ticket peut contenir des espaces ou retours à la ligne et dépasser la limite de taille. Le titre de création reste lisible sur une ligne, avec une ellipse s’il est tronqué. Un titre de ticket blanc donne l’identifiant seul.
- Une révision peut changer seulement le titre. Une demande identique réutilise la même PR sans réécriture de ses métadonnées.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Accepter un titre explicite non blanc sur une seule ligne, dans la limite documentée. L’appliquer à la création et à la réutilisation, y compris si la description est déjà à jour.
- **FR-002** — À la création sans titre explicite, dériver le titre de l’identifiant et du titre du ticket. À la réutilisation, conserver le titre existant si le titre explicite est omis.
- **FR-003** — Accepter exclusivement une description Markdown non blanche ou une paire résumé et vérifications non blancs. Valider les limites documentées et signaler les erreurs avant toute interaction de publication.
- **FR-004** — Conserver l’enveloppe existante avec le lien du ticket, le SHA et le statut des vérifications. Neutraliser les ouvertures de commentaires HTML dans le contenu éditorial des deux formats. Conserver intégralement les notes extérieures relues sur la PR.
- **FR-005** — Conserver les garanties de périmètre et de SHA et la compatibilité avec la vérification de publication, le suivi CI et la remise en revue. Les trois agents disposent du même contrat de publication.
- **FR-006** — Définir les sections de description dans le modèle du dépôt et demander dans le workflow un titre descriptif et l’emploi du modèle. Documenter l’interface et la compatibilité dans le README et le contrat.

### Entités principales

- Demande de publication éditoriale avec titre facultatif et l’une des deux formes de description.
- Demande de revue GitHub rattachée au ticket et à une révision vérifiée.

## Critères de réussite

- **SC-001** — Les scénarios de création, révision, révision du titre seul et rejeu identique aboutissent sur une seule PR pour le ticket.
- **SC-002** — Les deux formes de description acceptées restent lisibles et les cas invalides couverts sont tous rejetés avant publication.
- **SC-003** — Après remplacement du contenu géré, les deux notes encadrantes sont préservées à l’identique et le suivi comme la remise reconnaissent le SHA publié.

## Hypothèses

Le nommage des branches, la portée des opérations et les critères de remise actuels s’appliquent aux deux formes de description. Les délimiteurs de l’enveloppe restent réservés au suivi Meloetta.
