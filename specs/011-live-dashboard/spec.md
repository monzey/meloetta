# Spécification — Tableau de bord local en direct

**Branche** — `meloetta/GH-24`

**Date** — 2026-12-09

**Entrée** — GH-24, [Symphony §13.3–13.7](../../SPEC.md) et [métriques de GH-11](../009-codex-session-metrics/spec.md)

## Scénarios utilisateur et tests

### US1 — Consulter l’activité (P1)

L’opérateur identifie le ticket en cours, les relances et le dernier résultat des tickets traités. Il peut ouvrir l’issue et la PR depuis les liens disponibles.

**Test indépendant** — Simuler une exécution active, une relance et un échec définitif. Vérifier leurs horodatages, les motifs, les liens connus et les totaux de la session.

### US2 — Suivre la remise en revue (P1)

L’opérateur identifie une PR dont la CI est en cours et sait quand ce statut a été observé. Sans observation applicable, il voit que la CI est inconnue.

**Test indépendant** — Simuler la publication d’un premier commit, observer une CI en cours, puis publier un nouveau commit et vérifier que l’ancien statut ne lui est pas attribué.

### US3 — Garder la page à jour (P2)

L’opérateur reçoit les changements pendant la consultation et retrouve l’état courant après une coupure, sans recharger la page.

**Test indépendant** — Interrompre la connexion, changer l’état de l’orchestrateur, puis reconnecter le navigateur.

### US4 — Activer le tableau de bord au besoin (P2)

L’opérateur choisit le port via sa configuration de travail ou la ligne de commande. Il peut désactiver intégralement l’écoute en omettant ces réglages.

**Test indépendant** — Vérifier l’absence de listener par défaut, puis demander un port éphémère malgré la présence d’un port configuré.

### Cas limites

- La liste est vide avant la première tentative.
- Un ticket inconnu renvoie une erreur structurée avec le statut 404.
- Un client lent peut sauter des états intermédiaires et reçoit le dernier état disponible.
- Si l’adresse d’écoute est indisponible, Meloetta journalise l’erreur et poursuit l’orchestration.
- Les données sont conservées en mémoire pour la durée du processus. Après un changement de dépôt, la vue montre les tickets du dépôt courant et la tentative encore active, s’il en reste une.

## Exigences

### Exigences fonctionnelles

- **FR-001** — L’écoute est désactivée par défaut, limitée à la boucle locale si activée, configurable au démarrage et peut utiliser un port éphémère. Le port de la ligne de commande prime. Une erreur d’ouverture laisse l’orchestration continuer.
- **FR-002** — La page et l’instantané global exposent les tentatives actives, les relances avec délai et motif, le dernier résultat par ticket traité et son dernier événement horodaté. Les liens vers l’issue et la PR sont disponibles lorsqu’ils sont connus.
- **FR-003** — La page et l’instantané exposent les totaux de tokens et de durée issus des métriques de l’orchestrateur, y compris la durée des tentatives actives.
- **FR-004** — Le statut CI est celui de la dernière observation applicable au commit connu de la PR. Il est horodaté et explicitement inconnu en l’absence d’observation.
- **FR-005** — L’interface de lecture fournit un instantané global, un détail par identifiant de ticket et une erreur JSON 404 pour tout ticket inconnu. Toute action de commande reste hors périmètre.
- **FR-006** — Les réponses et le flux utilisent des champs dédiés. Ils excluent les secrets, les prompts, les sorties brutes de Codex et les erreurs brutes des intégrations.
- **FR-007** — La page charge l’instantané initial, reçoit les changements sans rechargement et se resynchronise à chaque reconnexion. La consommation du flux ne conditionne jamais la progression de l’orchestrateur.
- **FR-008** — Le lancement est documenté et la CI valide la compilation du frontend et les scénarios répertoriés.

### Entités

- **Tentative** — Ticket, phase courante, événements horodatés et compteurs de session.
- **Relance** — Ticket, numéro de tentative, échéance et motif.
- **Résultat** — Dernière issue d’une tentative et motif éventuel.
- **Publication** — PR et commit observés, état CI et date de l’observation.
- **Instantané** — État observé à une date donnée et métriques cumulées.

## Critères de réussite

- **SC-001** — Une consultation suffit à identifier le ticket actif, la relance et son motif, ainsi que l’échec définitif du scénario de validation.
- **SC-002** — La page distingue une CI en cours d’un état inconnu et date toute observation.
- **SC-003** — Une coupure suivie d’une reconnexion affiche l’état courant sans intervention de l’opérateur.
- **SC-004** — L’orchestrateur peut traiter des tickets sans ouvrir de port.

## Hypothèses

L’observation se limite aux tickets ayant fait l’objet d’une tentative dans le processus. Un port modifié en cours d’exécution prend effet au redémarrage. La vue publique n’exporte pas la charge utile brute de débit.
