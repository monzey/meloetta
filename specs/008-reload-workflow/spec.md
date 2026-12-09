# Spécification — Recharger le workflow (GH-5)

**Branche** — `GH-5`
**Création** — 2026-12-09
**Entrée** — GH-5, [Symphony §6.2–6.3 et §17.1](../../SPEC.md)

## Scénarios utilisateur et tests

### US1 — Appliquer une modification valide (P1)

L’opérateur modifie les instructions et les réglages de `WORKFLOW.md` pendant que Meloetta tourne. Les opérations suivantes utilisent les valeurs actualisées.

**Test indépendant** — Modifier le prompt et des réglages de sondage, de routage ou de session après le démarrage. Observer le cycle suivant, la session suivante et sa copie.

1. Un premier lancement ou une relance après la modification reçoit le nouveau prompt et les nouveaux réglages de lancement.
2. Le service applique la nouvelle cadence dès le premier cycle qui observe la modification. Les décisions ultérieures de réconciliation et de programmation des relances utilisent les réglages courants.
3. Une session en cours conserve ses paramètres de lancement et ses outils. Le nettoyage associé à cette session cible sa propre copie.

### US2 — Continuer à réconcilier pendant une erreur (P1)

L’opérateur enregistre une configuration invalide. Meloetta signale la cause, suspend les nouveaux lancements et continue de suivre les tickets avec la dernière configuration valide. Après correction, le service reprend les lancements.

**Test indépendant** — Rendre le workflow invalide avec une session active, fermer son ticket et laisser une relance devenir exigible. Corriger le workflow et observer la reprise.

1. Le service signale l’erreur et continue la réconciliation. Un ticket devenu terminal provoque l’arrêt et le nettoyage de sa copie.
2. Pendant l’erreur, une place libre et une échéance de relance ne déclenchent aucun lancement.
3. À la restauration d’un workflow valide, le service reprend les lancements éligibles, y compris si le fichier restauré est identique à la dernière version valide.
4. Si la configuration est invalide dès le démarrage, le service signale l’erreur et refuse de démarrer.

### Cas limites

- Une sauvegarde qui remplace le fichier et une disparition temporaire sont observées au chemin sélectionné au démarrage.
- Le passage à un autre dépôt oriente les nouveaux lancements vers ce dépôt. Les tickets déjà lancés restent suivis dans leur dépôt d’origine et les relances de l’ancien dépôt sont écartées.

## Exigences

### Exigences fonctionnelles

- **FR-001** Le service DOIT relire le workflow sélectionné avant chaque cycle de dispatch, y compris avant les relances exigibles. Le démarrage et le rechargement DOIVENT appliquer les mêmes validations utiles au lancement, dont le type de gestionnaire, ses paramètres résolus et la commande agent non vide.
- **FR-002** Une version valide DOIT appliquer ensemble le prompt et les réglages de sondage, de routage, de relance, d’espace de travail et d’intégration aux opérations suivantes qui les utilisent.
- **FR-003** Une version invalide ou illisible DOIT produire un diagnostic visible, bloquer les nouveaux lancements et conserver la dernière configuration valide pour réconcilier. Une configuration initiale invalide DOIT arrêter le démarrage avec un diagnostic.
- **FR-004** Dès qu’une version valide est de nouveau observée, le service DOIT reprendre les lancements éligibles sans redémarrage ni perte d’une relance encore applicable.
- **FR-005** La mise à jour DOIT préserver la cohérence des paramètres de lancement, des outils, du dépôt et de la copie associés aux sessions en cours.

### Entités

- **Workflow sélectionné** — Chemin du fichier et contenu que l’opérateur peut remplacer.
- **Configuration active** — Dernier ensemble validé d’instructions et de réglages.
- **Session et relance** — Tentatives en cours ou en attente, associées à un ticket de son dépôt.

## Critères de réussite

- **SC-001** Après une modification valide, le premier lancement suivant la prise en compte du fichier utilise le nouveau prompt et les nouveaux réglages, dans le même processus.
- **SC-002** Une fois l’erreur observée, aucun lancement initial ou de relance ne démarre. Le prochain contrôle réussi d’un ticket actif devenu terminal amorce son arrêt et son nettoyage.
- **SC-003** Le premier cycle applicable après la correction peut lancer un ticket ou une relance éligible. Un démarrage avec un fichier invalide lance zéro session.

## Hypothèses

- Les changements sont détectés au plus tard au prochain contrôle planifié. La cadence en vigueur détermine ce délai en l’absence d’autre activité.
- La commande agent conserve sa valeur par défaut lorsqu’elle est omise. Les profils et valeurs déjà pris en charge restent ceux du MVP.
- Les échéances calculées avant une modification restent valables. Une relance arrivée à échéance pendant une erreur attend un nouveau contrôle.
