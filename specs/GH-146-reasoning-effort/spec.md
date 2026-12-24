# GH-146 — Régler le niveau de raisonnement par agent

## User Scenarios & Testing

### US1 — Choisir un effort par workflow (P1)

Un opérateur privilégie la rapidité sur Grok et la profondeur sur Codex ou Claude Code.
Avec trois niveaux distincts, chaque agent doit recevoir uniquement le sien, même en secours.

### US2 — Ajuster sans interruption (P1)

Après un changement valide, la prochaine tentative utilise le nouveau niveau.
Une erreur conserve la configuration active et suspend les nouveaux départs jusqu’à correction. Une session en cours reste stable.

### Edge Cases

Une valeur vide, blanche, multiligne ou non textuelle doit échouer même pour un agent inactif.

## Requirements

### Functional Requirements

- FR-001 Chaque agent cité accepte son propre reasoning_effort dans WORKFLOW.md, sans espaces périphériques.
- FR-002 L’omission ou null laisse le choix à l’agent.
- FR-003 Refuser les cas limites au chargement et au rechargement, sans remplacer une configuration valide.
- FR-004 Appliquer les changements aux tentatives suivantes selon SPEC.md §§6.2 et 10.2.

### Key Entities

Le niveau appartient à un agent dans une version du workflow.

## Success Criteria

- SC-001 Les trois agents reçoivent le niveau choisi ou gardent leur défaut dans tous les cas prévus.
- SC-002 Une modification valide puis une invalide préservent le dernier choix valide sans redémarrage.

## Assumptions

Les niveaux disponibles dépendent du modèle et de la version de l’agent. Antigravity reste hors périmètre.
