# Spécification — Choisir le modèle Codex dans WORKFLOW.md

**Ticket** **GH-80**
**Créée le** 2026-12-13
**Périmètre Symphony** [SPEC.md](../../SPEC.md) §5.3.6 (réglages Codex), §6.2–6.3 (rechargement et validation), §17.1 et §17.5 (validation du workflow et contrat de l’agent).

## Scénarios et tests

### US1 — Choisir le modèle utilisé par Codex (P1)

L’opérateur peut choisir le modèle des tentatives Codex en ajoutant `codex.model` à son workflow. Le même fichier reste utilisable avec les réglages locaux de Codex si l’option est omise.

**Test indépendant** — Lancer une tentative avec un modèle renseigné, puis une avec l’option omise, et vérifier la sélection transmise à Codex.

1. Si le workflow indique un modèle valide, une tentative Codex utilise ce choix pendant toute sa session.
2. Si le bloc ou le champ est omis, ou si le champ vaut `null`, Codex résout son modèle par défaut.
3. Si le champ contient une chaîne vide ou composée uniquement de blancs, la validation échoue et identifie `codex.model`. Une valeur d’un autre type provoque une erreur de chargement.

### US2 — Changer le modèle pendant que le service tourne (P1)

L’opérateur peut changer ou retirer le choix du modèle sans redémarrer le service.

**Test indépendant** — Modifier le workflow d’un service en cours d’exécution et observer les tentatives lancées avant et après les modifications.

1. Un changement valide s’applique aux tentatives suivantes. Une session déjà lancée conserve son réglage initial.
2. Une modification invalide conserve la dernière configuration valide, déclenche une erreur visible et maintient la réconciliation. La validation suspend les nouveaux départs jusqu’à l’enregistrement d’un workflow valide.
3. Retirer le modèle ou le remettre à `null` rétablit le choix par défaut de Codex aux prochains départs.

### Cas limites

- La validation s’applique aussi lorsque Codex est un agent de secours ou qu’un autre agent est seul sélectionné.
- Codex détermine la disponibilité du modèle pour le fournisseur et le compte utilisés.

## Exigences

- **FR-001** Le workflow doit accepter `codex.model` comme chaîne facultative. Une chaîne doit contenir au moins un caractère autre qu’un blanc. Une valeur d’un autre type est rejetée, avec `null` traité comme une omission.
- **FR-002** Chaque nouvelle session Codex doit recevoir l’identifiant configuré tel quel si le modèle est renseigné. Une omission doit laisser Codex choisir son défaut local.
- **FR-003** Le service doit appliquer un changement valide aux tentatives suivantes sans redémarrer les sessions en cours.
- **FR-004** Le service doit conserver la dernière configuration valide et signaler un rechargement invalide. La validation préalable doit suspendre les nouveaux départs jusqu’à correction.
- **FR-005** Le README doit documenter le champ, sa validation, le défaut local et le rechargement.

### Entité

Le **réglage de modèle Codex** est un identifiant facultatif attaché à la configuration du workflow. Chaque tentative reçoit la valeur effective à son lancement.

## Critères de réussite

- **SC-001** Des vérifications automatisées couvrent le modèle explicite, le défaut local et le rejet des valeurs invalides.
- **SC-002** Sans redémarrage, une séquence de modifications valide, invalide puis corrigée montre l’application du nouveau choix, la suspension des départs et le rétablissement du défaut.

## Hypothèses

Le choix provenant du workflow appartient au profil Meloetta. Le fournisseur et le compte Codex déterminent quels identifiants sont utilisables.
