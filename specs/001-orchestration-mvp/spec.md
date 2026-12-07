# Spécification du MVP d’orchestration de Meloetta

**Branche de travail** — `main`

**Création** — 2026-12-07

**Statut** — Brouillon validé pour la planification

**Demande** — Faire passer un ticket éligible à une session d’agent de code dans un espace dédié,
avec une seule session à la fois et un suivi exploitable par l’opérateur.

## Clarifications

### Session 2026-12-07

- Q: Quel contenu Meloetta doit-il mettre à disposition de l’agent dans l’espace de travail avant sa première tentative ? → A: Une copie de travail du dépôt préparée automatiquement.

## Scénarios utilisateur et tests

### Scénario 1 — Lancer une session depuis un ticket (P1)

L’opérateur rend un ticket éligible dans le gestionnaire configuré. Meloetta transmet ses
instructions à l’agent et lui ouvre un espace de travail dédié.

**Valeur** — L’équipe peut confier un ticket à un agent sans préparer ni lancer la session à la main.

**Test indépendant** — Démarrer le service avec deux tickets éligibles de priorités différentes
et un ticket exclu. Observer les lancements sur plusieurs cycles.

1. Un ticket validé par les règles du dépôt déclenche une session dans son espace dédié. L’agent
   reçoit les instructions du dépôt et le contexte du ticket. La copie de travail est disponible
   dès le démarrage de la session.
2. Avec deux tickets éligibles et un seul créneau, le ticket le mieux classé démarre en premier.
   Le second attend la libération du créneau. Le ticket exclu ne déclenche aucune session.
3. Une configuration absente ou invalide bloque le démarrage et le diagnostic indique la cause.

### Scénario 2 — Reprendre après un incident (P1)

Quand une tentative échoue, l’opérateur peut suivre la relance et retrouver le travail déjà
effectué dans l’espace associé au ticket.

**Valeur** — Un incident passager ne requiert pas de surveillance permanente.

**Test indépendant** — Provoquer deux échecs transitoires sur un ticket éligible, puis laisser
l’agent terminer normalement.

1. Les relances suivent les délais croissants plafonnés de Symphony. Elles réutilisent
   l’espace du ticket et chaque relance est précédée d’une nouvelle vérification d’éligibilité.
2. Une sortie normale sur un ticket encore éligible déclenche une continuation après le délai
   prévu par Symphony. Si la relecture à l’échéance confirme que le ticket est devenu inéligible,
   la continuation est annulée.
3. Un échec permanent libère le créneau et produit un diagnostic. Le ticket reste exclu des
   nouveaux lancements jusqu’au redémarrage du service, afin de laisser l’opérateur corriger la cause.

### Scénario 3 — Retirer un ticket en cours (P1)

L’opérateur change l’état ou les critères de routage d’un ticket pour retirer le travail en cours.

**Valeur** — L’état du ticket garde autorité sur les exécutions.

**Test indépendant** — Faire tourner une session, puis passer le ticket en état terminal.
Rejouer le test avec un passage en état inactif non terminal.

1. À la prochaine vérification réussie, Meloetta arrête la session et annule les relances.
   Le créneau redevient disponible après l’arrêt effectif.
2. Un état terminal déclenche le nettoyage ciblé de l’espace associé. Un état inactif
   non terminal ou la perte du routage déclenche l’arrêt et conserve cet espace.

### Cas limites

- Si la lecture du gestionnaire échoue, Meloetta signale l’erreur, maintient les sessions
  en cours et retente la lecture au cycle suivant. La lecture échouée ne vaut pas changement d’état.
- Si un ticket apparaît plusieurs fois ou lors de cycles successifs, le service conserve
  une seule tentative active et au plus une relance programmée pour ce ticket.
- Si deux identifiants se ressemblent après normalisation, leurs espaces restent distincts.
  Une préparation qui ne permet pas de garantir un espace valide bloque le lancement.
- Si la copie du dépôt échoue, Meloetta journalise l’échec et ne lance aucune session pour
  cette tentative. En cas d’échec transitoire, la relance suit la règle FR-006.
- Si l’arrêt d’une session reste en cours, le créneau demeure occupé.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Au démarrage, Meloetta DOIT charger `WORKFLOW.md` depuis le chemin explicite
  ou, par défaut, depuis le répertoire courant. Une configuration illisible ou invalide DOIT
  empêcher tout lancement et produire un diagnostic visible. **Symphony §5–6.**
- **FR-002** — Le service DOIT interroger périodiquement un gestionnaire configuré. Il DOIT
  appliquer les critères d’éligibilité et l’ordre de priorité de Symphony avant chaque premier
  lancement. **Symphony §8.1–8.2, §11.**
- **FR-003** — Le service DOIT autoriser au plus une session active à la fois et empêcher
  les lancements en double pour un même ticket. **Symphony §7, §8.3.**
- **FR-004** — Le service DOIT attribuer à chaque ticket un espace stable et distinct, vérifier
  qu’il se trouve dans la racine autorisée et utiliser cet espace comme répertoire de travail
  de la session. Une nouvelle tentative du même ticket DOIT retrouver son espace tant qu’il
  existe. Avant la première session, Meloetta DOIT préparer automatiquement une copie de travail
  du dépôt configuré. Si la préparation échoue, la tentative DOIT se terminer en erreur avant
  tout lancement. Les relances DOIVENT préserver les modifications de la copie existante.
  **Symphony §9.1–9.3, §9.5.**
- **FR-005** — Le service DOIT démarrer une session via une intégration d’agent et lui fournir
  les instructions du workflow rendues avec les données du ticket et de la tentative.
  Le contexte transmis à l’agent DOIT exclure les identifiants d’accès du gestionnaire.
  **Symphony §5, §10, §15.**
- **FR-006** — Après un échec transitoire, le service DOIT programmer une relance avec le délai
  exponentiel plafonné de Symphony. Après une sortie normale, il DOIT programmer une continuation
  selon le délai Symphony. À l’échéance, il DOIT revérifier l’état et le routage du ticket, puis
  lancer la tentative seulement si les conditions d’éligibilité et de capacité sont remplies.
  Un échec permanent DOIT être journalisé et libérer le créneau, sans relance programmée ni
  nouveau lancement du ticket avant le redémarrage du service. **Symphony §8.4, §10.6.**
- **FR-007** — À chaque cycle, le service DOIT relire les tickets en cours par identifiant,
  arrêter les sessions devenues inéligibles et annuler leurs relances. Une erreur de lecture
  DOIT être visible et laisser la session en cours jusqu’à une nouvelle vérification.
  **Symphony §8.4–8.5, §11.**
- **FR-008** — Lorsqu’un ticket en cours ou en attente de relance est confirmé terminal, le service
  DOIT nettoyer son espace après l’arrêt effectif de la session, le cas échéant. Un retrait
  non terminal DOIT conserver l’espace. Les tickets seulement en attente de relance DOIVENT être
  relus à leur échéance. Si cette relecture confirme un état terminal, le nettoyage et l’annulation
  DOIVENT précéder tout nouveau lancement du ticket. Si le nettoyage échoue, le service DOIT
  journaliser l’échec et libérer le créneau dès la fin effective de la tentative. Tant que le
  service tourne, la copie reste interdite à la réutilisation jusqu’à un nettoyage réussi. Si
  le ticket redevient éligible, le service DOIT retenter le nettoyage avant de préparer une
  nouvelle copie. **Symphony §8.4–8.5, §9.**
- **FR-009** — Les journaux DOIVENT permettre de suivre le lancement, la fin, les erreurs, les
  relances et le motif d’arrêt par ticket et, dès attribution, par session. Les secrets
  DOIVENT rester absents des journaux. **Symphony §13, §15.**
- **FR-010** — L’équipe DOIT pouvoir valider la même orchestration avec un gestionnaire et un
  agent simulés localement, puis avec un gestionnaire et un agent réels. Le premier essai réel
  DOIT utiliser un ticket de test et un espace dédiés. **Symphony §3.2, §17–18.**

### Entités principales

- **Ticket** — Identité stable, référence lisible, titre, état, priorité, date de création,
  étiquettes et indication de routage.
- **Workflow du dépôt** — Politique versionnée définissant les règles de sélection et les
  instructions de l’agent.
- **Espace de travail** — Répertoire dédié à un ticket, réutilisable entre les tentatives.
- **Tentative** — Exécution liée à un ticket et à son espace, corrélée à une session dès que
  celle-ci possède un identifiant.
- **Relance** — Tentative future associée à un ticket, à une échéance et à un motif.

## Critères de réussite

### Résultats mesurables

- **SC-001** — En environnement de test nominal, un ticket réel éligible est pris en charge
  au premier cycle de lecture réussi disposant d’un créneau. L’essai produit une session réelle
  à laquelle sont transmis les instructions et le contexte attendus. Dans la copie préparée
  automatiquement, l’agent effectue la modification de test demandée et le dépôt source
  reste intact. **FR-001, FR-002, FR-004, FR-005, FR-010.**
- **SC-002** — Sur trois cycles consécutifs présentant deux tickets éligibles et un ticket
  exclu, le nombre de sessions actives reste inférieur ou égal à un, aucun ticket n’est lancé
  en double et le ticket exclu déclenche zéro session. **FR-002–FR-003.**
- **SC-003** — Après deux échecs provoqués, chacune des deux relances respecte son échéance et
  retrouve le même espace. La continuation normale respecte également son échéance. Un échec
  permanent provoqué donne zéro nouveau lancement au cours des trois lectures suivantes.
  **FR-004, FR-006.**
- **SC-004** — La première vérification réussie qui confirme un retrait déclenche l’arrêt.
  Dans les deux essais, une session est active au moment du retrait. La recette vérifie sa fin
  effective avant libération du créneau, le devenir prévu de l’espace et l’absence de relance. **FR-007–FR-008.**
- **SC-005** — À partir des seuls journaux, un opérateur retrouve le ticket, la session, l’ordre
  des tentatives et le motif de fin dans les trois scénarios. **FR-009.**

## Hypothèses et périmètre

- Le MVP cible une seule instance, un dépôt, un gestionnaire configuré, un agent configuré
  et un créneau. Le choix du gestionnaire concret relève du plan. L’opérateur fournit les
  accès au périmètre autorisé et conserve la maîtrise des états du ticket.
- Le passage d’un ticket à un état terminal est observé par Meloetta. La mise à jour automatique
  des tickets et la livraison du travail produit par l’agent sortent du périmètre du MVP.
- Le chargement initial, le nettoyage des espaces terminaux observés en cours d’exécution
  et les relances pendant la vie du service entrent dans le MVP. Le rechargement à chaud,
  le balayage au démarrage, les hooks de cycle de vie, la détection d’inactivité de l’agent
  et la reprise de la file après redémarrage sont reportés.
- L’interface d’administration, les workers distants et les intégrations supplémentaires sont
  reportés. Le plan reprend les contraintes de la [constitution](../../.specify/memory/constitution.md).
- Les références pointent vers le [contrat Symphony](../../SPEC.md). Ce jalon couvre un sous-ensemble
  des exigences de conformité de sa section 18.1.
