# Spécification GH-4 — Continuer plusieurs tours Codex dans la même session

**Branche de travail** — `meloetta/GH-4` · **Création** — 2026-12-07 · **Statut** — Validée pour la planification

**Demande** — Permettre à Codex de poursuivre un ticket en conservant le contexte de sa tentative.

## Scénarios utilisateur et tests

### US1 — Poursuivre un ticket encore éligible (P1)

L’opérateur fixe un plafond de tours par tentative pour permettre à Codex de reprendre le travail avec le contexte déjà acquis.

1. Avec un plafond de deux et un ticket toujours éligible, deux tours aboutissent dans une seule session, puis celle-ci se ferme.
2. Avec un plafond de un, seul le premier tour est lancé. Zéro et les valeurs non entières ou négatives sont refusés.

### US2 — Arrêter une tentative avant le plafond (P1)

L’opérateur retire le ticket ou l’agent rencontre un échec. La tentative s’arrête sans lancer de nouveau tour.

1. Si la relecture entre deux tours confirme une disparition, un état inactif ou un retrait du routage, la session se ferme. Un retrait terminal déclenche le nettoyage prévu.
2. Si un tour échoue ou si la relecture échoue, la tentative se termine en erreur et applique la politique de relance existante.

### Cas limites

Le dernier tour réussi est lui aussi suivi d’une relecture. Le plafond s’applique à chaque tentative. Une panne de lecture lors de la réconciliation périodique laisse le tour en cours se poursuivre. Après un tour réussi, une panne de la relecture dédiée arrête la tentative et déclenche la relance transitoire.

## Exigences

- **FR-001** — Accepter un entier strictement positif pour `agent.max_turns`, avec 20 par défaut et sans dépasser le plafond. **Symphony §5, §6, §16.5.**
- **FR-002** — Conserver le processus, le thread et la copie pendant la tentative. Fournir l’instruction complète au premier tour et une consigne de continuation aux tours suivants. **Symphony §7.1, §10.2–10.3.**
- **FR-003** — Relire le même ticket après chaque succès et vérifier l’état actif, le routage et les labels requis avant tout nouveau tour. Appliquer le traitement existant des retraits. **Symphony §8.2, §16.5.**
- **FR-004** — Fermer la session sur échec de tour ou échec de relecture et traiter la fin selon la politique de relance existante. **Symphony §10.3, §16.5–16.6.**

### Entités

Une tentative possède une session et un plafond de tours. Une session associe un processus à un thread. Chaque tour possède son propre identifiant.

## Critères de réussite

- **SC-001** — Avec un plafond de deux et deux succès, observer exactement deux tours et une seule session.
- **SC-002** — Pour un retrait après le premier tour ou un échec du deuxième avec un plafond de trois, observer zéro tour supplémentaire.

## Hypothèses

La consigne de continuation est fixe. La relance inter-tentatives, la réconciliation périodique et la configuration explicite du dépôt restent en place.
