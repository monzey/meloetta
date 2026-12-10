# Spécification — Suivre les métriques de tous les agents

**Branche** — `meloetta/GH-37`

**Date** — 2026-12-10

**Statut** — Validée pour la planification

**Entrée** — GH-37 et [Symphony](../../SPEC.md) §4.1.6, §4.1.8, §7.3, §13.1, §13.3–13.5, §17.5–17.6.

## Scénarios utilisateur et tests

### US1 — Suivre une tentative Antigravity (P1)

L’opérateur souhaite suivre la consommation et le temps de travail dès le lancement.

**Test indépendant** — Lancer une tentative qui communique ses compteurs par étape, suivis du cumul final, puis une tentative sans compteur.

1. La durée augmente dès le lancement, même sans notification de consommation.
2. Les étapes alimentent la consommation active. Un cumul final identique à la somme des étapes laisse ce montant identique.
3. En l’absence de compteurs, l’interface le signale et continue à afficher la durée. La fin de la tentative reste journalisée.

### US2 — Comparer les agents sur un même service (P1)

L’opérateur souhaite comparer la consommation et le temps de travail avant et après une bascule d’agent.

**Test indépendant** — Faire exécuter un ticket par Codex puis Antigravity après épuisement du quota. Relever les métriques pendant la seconde tentative et après sa fin.

1. Les totaux globaux correspondent à la somme des agents. Chaque tentative est attribuée à l’agent qui l’a exécutée.
2. La durée de la tentative active est comprise dans le cumul de son agent et dans le total global. Après la fin, les deux cumuls conservent sa durée une seule fois.
3. Les journaux identifient l’agent de chaque tentative, y compris si elle se termine en échec ou après annulation.

### Cas limites

- Une mesure partielle met à jour seulement les champs valides. Une valeur de zéro explicitement communiquée est une mesure disponible.
- Une mise à jour répétée ou inférieure pour un même compteur ne réduit ni ne gonfle le cumul. Les événements d’une tentative déjà terminée ne le modifient pas.

## Exigences

### Exigences fonctionnelles

- **FR-001** Le service DOIT relever les compteurs d’entrée, de sortie et totaux de tout agent, y compris les mesures d’étape et de fin d’Antigravity. Les valeurs absentes ou invalides restent inconnues jusqu’à réception d’une valeur valide.
- **FR-002** Le service DOIT suivre la durée de toute tentative, de son lancement à sa fin, avec ou sans consommation déclarée, pour toutes les issues d’exécution.
- **FR-003** Le service DOIT fournir des cumuls globaux et par agent pour les trois compteurs et la durée, y compris en cours de tentative. Chaque mesure et chaque durée sont comptées une seule fois.
- **FR-004** L’interface d’observation DOIT montrer les totaux globaux en tête, la ventilation par agent et la durée et les compteurs disponibles de chaque tentative active. Elle DOIT signaler l’absence de compteurs sur une tentative active.
- **FR-005** Le journal de métriques DOIT attribuer chaque notification exploitable et la fin de chaque tentative à l’agent concerné.
- **FR-006** Les consommateurs existants DOIVENT conserver l’accès aux agrégats propres à Codex et à la dernière information de limite reçue dans les journaux.

### Entités

- **Tentative** — Agent, durée écoulée et compteurs éventuellement communiqués.
- **Cumuls du service** — Compteurs et durée agrégés par agent et pour l’ensemble du service.

## Critères de réussite

- **SC-001** Deux étapes indiquant 12 puis 5 tokens et un résultat total de 17 donnent 17 tokens visibles pour la tentative et dans les cumuls.
- **SC-002** Après 2 secondes sur Codex, une tentative Antigravity active depuis 3 secondes affiche une durée globale de 5 secondes, ventilée en 2 et 3 secondes. Sa fin après 4 secondes porte le cumul global à 6 secondes.
- **SC-003** Une tentative sans mesure de consommation de 3 secondes contribue 3 secondes à son agent et produit un journal de fin attribué à cet agent.

## Hypothèses

Les cumuls couvrent la vie du processus Meloetta. La durée inclut la préparation de la copie et l’arrêt de la tentative, comme pour le suivi Codex existant.
