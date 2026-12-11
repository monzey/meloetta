# Spécification — Dossiers Spec Kit par ticket (GH-55)

**Branche de publication** `meloetta/GH-55`

**Demande** Éviter les collisions de dossiers de spécification entre copies de travail Meloetta.

## Scénarios et tests

### US1 — Démarrer deux tickets en parallèle (P1)

Deux agents partent du même commit et préparent chacun la spécification de leur ticket.
Chaque préfixe identifie le ticket et reste stable quel que soit l’état des autres copies.

**Test indépendant** Deux copies du même commit démarrent GH-49 et GH-50 avec le même titre.
Elles obtiennent deux préfixes distincts qui reprennent leurs numéros respectifs.

### US2 — Reprendre une spécification (P1)

Un agent reprend le dossier du ticket à l’étape déjà atteinte, y compris si le titre de
l’issue a changé. La planification et la vérification des prérequis utilisent ce dossier.

**Test indépendant** Après création du dossier, relancer la préparation avec un autre titre.
Le chemin et le contenu du document existant sont conservés. Le plan et les prérequis ciblent
la même fonctionnalité sur la branche du ticket, puis en HEAD détaché.

### US3 — Poursuivre une spécification historique (P2)

Un agent qui a identifié le dossier d’un ancien ticket le sélectionne par son chemin complet
sous `specs/`. Le plan et les prérequis continuent de fonctionner, y compris lorsque deux
dossiers historiques ont le même préfixe numérique.

**Test indépendant** Sur une branche de ticket, sélectionner un dossier historique parmi
plusieurs de même préfixe et vérifier que les commandes ciblent exactement le chemin demandé.

### Cas limites

- Plusieurs dossiers portent le préfixe du même ticket. La préparation et la résolution
  signalent l’ambiguïté au lieu de choisir arbitrairement.
- Un dossier de ticket existe sans spécification. La reprise termine la préparation au même endroit.
- Le modèle de départ manque. La préparation signale l’erreur avant de créer le dossier
  ou de changer la sélection.
- La sélection locale contient un chemin mémorisé pour un autre ticket. La branche de ticket
  fournit l’identité courante. En HEAD détaché, le workflow rétablit la sélection à partir
  du ticket avant de l’utiliser.

## Exigences

- **FR-001** Chaque nouveau dossier de ticket doit porter un préfixe dérivé de son identifiant
  GitHub et distinct des anciens préfixes séquentiels.
- **FR-002** À la reprise, la préparation doit rechercher le dossier par identifiant avant
  d’utiliser le titre. Elle doit conserver le document existant et refuser une sélection ambiguë.
- **FR-003** La planification, les tâches et la vérification des prérequis doivent résoudre le
  même dossier dans une copie sur la branche de ticket ou en HEAD détaché après sélection.
- **FR-004** Un dossier historique doit rester sélectionnable par son chemin, sans migration.
- **FR-005** Le workflow de dépôt doit transmettre l’identifiant du ticket au démarrage
  de la spécification, vérifier la sélection à la reprise et réutiliser les artefacts existants.

## Critères de réussite

- **SC-001** Les deux créations parallèles de l’US1 produisent exactement un dossier par ticket,
  avec deux préfixes distincts.
- **SC-002** La reprise de l’US2 conserve un seul dossier et le contenu du document.
- **SC-003** Les commandes de l’US2 et de l’US3 rendent le chemin attendu sur chaque type de copie testé.

## Hypothèses et conformité Symphony

- Un ticket GitHub a un identifiant unique dans le dépôt. Meloetta lui attribue une copie
  de travail dédiée. Une reprise historique peut s’appuyer sur les artefacts ou le diff du ticket
  pour identifier son dossier.
- La convention relève du prompt de dépôt et des outils utilisés dans la copie par ticket
  (Symphony §4.2, §5.4 et §9.1–9.3). Elle ne change ni les entrées du prompt ni le cycle
  de vie des copies.
