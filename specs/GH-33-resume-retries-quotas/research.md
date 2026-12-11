# Choix de conception

## Stockage local

**Décision** — Remplacer atomiquement un fichier JSON versionné dans la racine des copies et synchroniser le fichier puis son répertoire. Distinguer les entrées valides et invalides lors de la lecture.

**Motif** — Une seule autorité modifie la file et le quota. Un instantané les met à jour ensemble et évite de relire des fragments écrits pendant un arrêt.

**Alternatives examinées** — Un journal ou une base locale ajouterait une politique de compaction ou une dépendance. Des fichiers par ticket compliqueraient la mise à jour coordonnée avec le quota.

## Échéances et réconciliation

**Décision** — Enregistrer les échéances en UTC et reconstituer les délais monotones. Rafraîchir les tickets avant réarmement et à l’échéance. Conserver la revendication de la relance le temps d’une erreur de rafraîchissement.

**Motif** — Le temps d’arrêt compte dans le délai. La réservation empêche une lecture globale des candidats de contourner la validation ciblée.

**Alternative examinée** — Repartir du délai initial prolongerait artificiellement chaque attente.

## Tentatives et publication

**Décision** — Enregistrer la reprise dès le lancement et l’actualiser quand l’orchestrateur connaît l’étape de publication ou la cible de CI. L’adaptateur redémarre avec la copie et le contexte existants. Un changement de configuration de publication rend l’ancienne cible caduque.

**Motif** — Le système peut reprendre via les adaptateurs existants sans déclarer un processus précédent actif. La remise reprend avec ses vérifications de PR, SHA et CI.

**Alternative examinée** — Rattacher les processus ou leurs identifiants de session dépendrait de garanties que les adaptateurs actuels ne fournissent pas.
