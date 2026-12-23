# Filtrer les tickets par personne assignée

GH-111 · 2026-12-23 · Validée

## User Scenarios & Testing

### User Story 1 - Partager un tableau (P1)

Un opérateur cible monzey sur GitHub ou GitHub Projects. À critères égaux,
il reçoit les tickets de Monzey seul ou avec Alice, jamais ceux d’Alice seule
ni les tickets sans affectation. Sans filtre, les quatre restent candidats.

### User Story 2 - Transférer le travail (P1)

Quand monzey est retiré, le prochain contrôle arrête le travail actif ou
annule la reprise. Une nouvelle affectation permet une nouvelle sélection.

### Edge Cases

Un bloqueur actif, un label requis absent, un état inactif ou un autre dépôt
empêchent toujours le lancement, même avec la bonne affectation.

## Requirements

### Functional Requirements

- FR-001 Accepter un login facultatif dans les deux profils et documenter sa validation.
- FR-002 Comparer tous les logins à chaque sélection et lecture par identifiant, conserver les autres contrôles et les tickets visibles.
- FR-003 Réévaluer les changements à la réconciliation et à la reprise.

### Key Entities

Le ticket porte zéro à plusieurs affectations. Le workflow cible au plus un login.

## Success Criteria

- SC-001 Les deux profils produisent les résultats attendus pour les cinq cas de US1.
- SC-002 Aucun lancement après retrait constaté, nouvelle sélection possible dès le retour.

## Assumptions

Login littéral sans @, espaces périphériques ignorés, comparaison sans casse ASCII.
Accepter uniquement une chaîne non vide de lettres et chiffres ASCII ou tirets.
Symphony §§4.1.1, 5.3.1, 8.2, 11.1–11.2. Aucune modification des affectations sur GitHub.
