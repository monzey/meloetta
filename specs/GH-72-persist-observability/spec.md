# Spécification de fonctionnalité — Persistance de l’observabilité

**Ticket** GH-72

**Créée le** 2026-12-13

## Scénarios utilisateur et tests

### US1 — Retrouver les cumuls au redémarrage (P1)

L’opérateur retrouve les tokens et la durée cumulés du service et de chaque
agent quand il redémarre avec la même racine, le même workflow et le même dépôt.
Ces cumuls permettent de suivre la consommation au-delà d’une session.

**Test indépendant**. Traiter des tickets avec deux agents et vérifier après
redémarrage les quatre compteurs par agent et leur somme globale. Une nouvelle
tentative ajoute sa propre consommation aux cumuls restaurés.

1. Après un redémarrage, les totaux affichés correspondent à ceux des
   tentatives déjà comptabilisées.
2. À la fin d’une nouvelle tentative, la somme inclut la consommation
   restaurée et la consommation de cette tentative.

### US2 — Retrouver les derniers résultats (P2)

L’opérateur retrouve le dernier résultat des tickets traités, avec la dernière
revue et l’état de CI observé lorsqu’ils sont disponibles.

**Test indépendant**. Enregistrer plus de 50 résultats, dont plusieurs pour un
même ticket, puis vérifier après redémarrage les 50 tickets les plus récents,
à raison d’un résultat par ticket, avec les liens et l’état de CI.

1. Après le redémarrage, les liens et l’état CI observé apparaissent sur la
   fiche restaurée.
2. Quand un ticket reçoit un nouveau résultat, celui-ci remplace le précédent
   et fait remonter le ticket dans l’ordre de conservation.

### US3 — Continuer lorsque l’historique est indisponible (P3)

L’opérateur récupère ses relances et délais de quota même si les données du
tableau de bord sont inutilisables.

**Test indépendant**. Redémarrer avec des relances et un quota valides et faire
varier l’état d’observabilité (absent, illisible, corrompu, version inconnue ou
autre dépôt). Vérifier que les cumuls repartent de zéro avec un avertissement
structuré et que la reprise de l’orchestration réussit.

1. Un état invalide produit un avertissement et un tableau de bord sans
   historique restauré. Les relances et délais de quota valides restent actifs.

### Cas limites

- Une interruption pendant l’écriture laisse le dernier instantané complet
  disponible. Une erreur d’écriture produit un avertissement et le service
  poursuit son travail.
- Le changement de dépôt dans le même workflow sélectionne son propre
  historique, y compris si un ancien fichier est copié sous le nouveau nom.
- La durée des tentatives terminées est conservée. Le temps écoulé des sessions
  en cours continue à être calculé en direct.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Conserver les tokens d’entrée, de sortie, totaux et la durée
  terminée par agent. Recalculer les cumuls globaux à partir de ces valeurs.
- **FR-002** — Conserver 50 derniers résultats au plus par ordre de résultat,
  identifiés par ticket, avec l’identifiant, le titre, le lien, le dernier
  événement, le dernier résultat et la dernière observation de revue/CI disponible.
- **FR-003** — Écrire un instantané JSON privé dans `workspace.root` avec
  remplacement atomique et synchronisation sur disque. Isoler l’instantané
  par chemin de workflow et par dépôt, séparément de la reprise critique.
- **FR-004** — Utiliser un état d’observabilité vide et un avertissement structuré
  quand l’instantané est absent, illisible, corrompu, incompatible ou hors
  périmètre. Poursuivre l’orchestration en cas d’erreur d’écriture.
- **FR-005** — Exclure les secrets, les sorties brutes d’agent, les logs de
  commande, les variables d’environnement et les diagnostics libres. Filtrer
  les titres et les liens retenus avant leur écriture.
- **FR-006** — Décrire la persistance dans `SPEC.md` §13.5 et §18.2 et dans
  `README.md`. Couvrir les nouveaux comportements par des tests automatisés.

### Entités principales

- **Cumul d’agent** — Consommation agrégée par type d’agent.
- **Résultat récent** — Métadonnées d’un ticket, résultat et dernière revue/CI.
- **Instantané** — Version, identité du périmètre, cumuls et historique.

## Critères de réussite

- **SC-001** — Les quatre compteurs par agent et les quatre cumuls globaux
  correspondent aux valeurs enregistrées après un redémarrage.
- **SC-002** — Au plus 50 tickets distincts sont restaurés avec leur dernière
  observation de revue/CI, et le dernier résultat remplace une entrée précédente.
- **SC-003** — Chacun des cinq états invalides émet un avertissement structuré,
  avec reprise des relances et des quotas valides.
- **SC-004** — Les tests d’écriture montrent que le fichier publié est un
  instantané complet et que les données exclues en sont absentes.

## Hypothèses et conformité à Symphony

- Une instance écrit pour un périmètre donné, comme pour la reprise existante.
- La collecte se poursuit lorsque le serveur HTTP du tableau de bord est désactivé.
- `SPEC.md` §2.1, §8.4 et §14.3 gouvernent la reprise sur disque et via le
  tracker. Les §13.4 et §13.7 rendent les surfaces d’observabilité facultatives.
  Le §13.5 définit la comptabilisation et le §18.2 couvre les extensions.
