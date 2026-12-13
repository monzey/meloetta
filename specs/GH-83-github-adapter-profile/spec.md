# Spécification — Profil GitHub et posture de sécurité (GH-83)

**Créée le** 2026-12-13
**Statut** Prête pour la planification

## Scénarios et vérifications

### US1 — Comprendre le contrat GitHub (P1)

Un exploitant doit pouvoir configurer la lecture des issues et diagnostiquer un
échec à partir d’un profil unique accessible depuis le README.

1. En suivant le lien du README, il trouve le périmètre, la configuration, les
   règles de lecture et les champs normalisés.
2. En partant d’un diagnostic public de configuration ou de lecture GitHub, il
   retrouve une catégorie Symphony stable et une explication lisible.
3. Avant d’autoriser un outil natif ou de rejouer un appel, il identifie les
   arguments, les mutations, les permissions et le résultat attendus.

### US2 — Déployer les agents sans intervention (P2)

Un exploitant doit pouvoir choisir les limites de confiance de son déploiement.

1. Pour chacun des quatre agents, le README explique quelle politique gouverne
   les permissions et ce qu’il advient d’une demande interactive.
2. Avant un déploiement en production, le README indique où conserver les
   jetons, quels accès restreindre et comment limiter le routage et les échecs.

### US3 — Identifier le contrat Symphony et les choix Meloetta (P3)

Un lecteur doit pouvoir identifier les fonctionnalités livrées et la portée des
restrictions de Meloetta.

1. L’introduction du README annonce la concurrence configurable. La section
   dédiée indique le défaut et la valeur de l’exemple du dépôt.
2. Dans la liste des extensions Symphony, le lecteur retrouve les extensions
   livrées et les références aux restrictions volontaires de Meloetta.

### Cas limites

- Un même message peut couvrir plusieurs causes déterminées par le contexte.
- Une réponse de quota peut engager un délai sans changer le résultat courant.
- Une CLI headless peut refuser une action sans mettre fin immédiatement à son
  processus. La documentation distingue le comportement de la CLI du traitement
  de ses diagnostics par Meloetta.

## Exigences

- **FR-001** Publier et lier le profil GitHub couvrant la configuration, le périmètre,
  la pagination, les quotas et la normalisation (§11.2–11.3).
- **FR-002** Associer chaque forme publique de diagnostic GitHub issue du tracker ou
  de sa configuration à une catégorie stable et à un message lisible (§11.4).
- **FR-003** Décrire les trois outils natifs, leurs schémas, mutations, périmètres,
  résultats, erreurs, possibilités de reprise et limites d’appel (§10.5, §11.2).
- **FR-004** Rassembler dans le README les garanties de workspace et de secrets,
  les défauts et surcharges Codex, la politique headless des trois CLI et les
  mesures de durcissement de production (§10.5, §15.1–15.5).
- **FR-005** Corriger l’introduction du README et indexer dans SPEC.md les
  extensions livrées (#69, #70, #71, agents CLI) et les restrictions #82.

## Critères de réussite

- **SC-001** Le profil est accessible en un lien depuis le README et chaque forme
  recensée de diagnostic public correspond à une catégorie du §11.4.
- **SC-002** Le README permet de retrouver la politique effective pour les quatre
  agents et les trois surcharges Codex.
- **SC-003** Les liens documentaires valident et les cibles locales prescrites
  passent. Le workflow CI exécute la suite complète après publication.

## Périmètre et hypothèses

La livraison décrit les comportements existants à partir du code, des tests
contractuels et des fonctionnalités déjà livrées. Elle ne modifie aucun
comportement à l’exécution.
