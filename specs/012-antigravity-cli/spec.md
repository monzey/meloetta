# Spécification — Exécuter un ticket avec Antigravity CLI

**Branche** — `meloetta/GH-26`

**Date** — 2026-12-10

**Entrée** — GH-26 et [Symphony](../../SPEC.md) §3.2, §5.3, §5.5, §8.4, §10.7, §12, §13, §15.2–15.3 et §17.4–17.5.

## Scénarios utilisateur et tests

### US1 — Sélectionner et exécuter un agent (P1)

L’opérateur sélectionne Antigravity pour un workflow et configure son exécutable. Les workflows existants gardent Codex par défaut.

**Test indépendant** — Charger un workflow sans moteur explicite, puis avec Antigravity. Le faux exécutable doit recevoir le prompt rendu dans la copie du ticket. Vérifier le diagnostic avec un nom inconnu, un exécutable indisponible ou une configuration exigeant la publication ou la revue.

### US2 — Suivre et arrêter le travail (P1)

L’opérateur suit l’activité et distingue les échecs, les refus et les problèmes d’authentification. Le service continue à appliquer ses règles de retrait et de délai.

**Test indépendant** — Émettre un démarrage et des événements de progression, puis simuler un refus avec une sortie à zéro. Vérifier les motifs exposés, l’arrêt sur annulation ou sur délai et l’attribution des métriques.

### US3 — Récupérer et reprendre le travail (P1)

L’opérateur reçoit la copie en fin normale. Le service suspend les reprises du ticket dans cette copie jusqu’au réarmement explicite. Le réarmement repart des fichiers conservés.

**Test indépendant** — Vérifier l’absence de relance au prochain sondage et après redémarrage. Réarmer la copie, relancer et retrouver le fichier écrit lors de la première tentative.

### Cas limites

- Une sortie à zéro avec un refus, un résultat non réussi ou un flux interrompu signale un échec.
- Un retrait de l’éligibilité arrête le travail en cours. Les règles existantes de nettoyage des tickets terminaux s’appliquent.
- Un échec de lecture du tracker au moment de la remise ne relance pas une exécution locale déjà réussie.
- Si l’enregistrement de la remise échoue, l’opérateur voit un échec et le processus suspend le ticket.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le choix du moteur est explicite au niveau du workflow et vaut Codex par défaut. Un nom inconnu ou un exécutable indisponible donne un diagnostic explicite.
- **FR-002** — Antigravity reçoit le prompt rendu dans la copie du ticket, en mode non interactif. Les jetons GitHub du service restent dans le processus hôte.
- **FR-003** — Le moteur relève de la gestion d’arrêt, de retrait, de délai et de relance du service. Une authentification absente, un refus ou un échec est visible. La fin normale exige un résultat de succès sans blocage et une sortie réussie.
- **FR-004** — Les événements de session et de progression alimentent le suivi. L’activité Antigravity laisse les métriques Codex attribuées à Codex. L’absence de mesures équivalentes est explicite.
- **FR-005** — Une fin normale remet la copie à l’opérateur et suspend les reprises de ce travail, même après redémarrage. Le réarmement explicite conserve les fichiers. Le mode de reprise est documenté.
- **FR-006** — Un workflow Antigravity qui configure les outils GitHub de publication ou de revue reçoit un diagnostic de configuration.
- **FR-007** — L’intégration est couverte avec un faux exécutable et documente une recette sur un ticket de test pour un opérateur déjà authentifié.

### Entités

- **Workflow** — Sélection d’agent et exécutable associé.
- **Tentative** — Ticket, copie, prompt, activité et résultat.
- **Remise locale** — État persistant rattaché à la copie du ticket.

## Critères de réussite

- **SC-001** — Le scénario de compatibilité sélectionne Codex sans modifier le workflow existant. Le scénario Antigravity reçoit le prompt attendu et ne reçoit aucun des jetons GitHub injectés pour le test.
- **SC-002** — Les scénarios de refus, d’authentification absente et de flux incomplet donnent chacun un motif visible et aucune remise locale. Un arrêt interrompt le faux agent.
- **SC-003** — Après une remise locale, aucun nouveau lancement n’a lieu sur les sondages de validation ni au redémarrage. Un réarmement permet un nouveau lancement dans la même copie.

## Hypothèses

L’installation et l’authentification Antigravity relèvent de l’opérateur. Une reprise Meloetta lance une nouvelle conversation et conserve le contexte présent dans les fichiers de la copie. Le suivi de publication et de revue Antigravity est hors périmètre.
