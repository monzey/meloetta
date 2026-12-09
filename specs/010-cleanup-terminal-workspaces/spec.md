# Spécification — Nettoyer les copies terminales au démarrage

**Branche** — `GH-7`
**Création** — 2026-12-09
**Entrée** — GH-7, [Symphony §8.1, §8.6, §9.5, §11.1 et §17.2–17.4](../../SPEC.md)

## Scénarios utilisateur et tests

### US1 — Nettoyer les copies des tickets fermés (P1)

Quand l’opérateur démarre Meloetta, le service libère l’espace utilisé par les copies des tickets déjà terminaux dans le dépôt configuré. Les copies encore utiles restent disponibles.

**Test indépendant** — Préparer des copies appartenant à des tickets terminaux et non terminaux, puis démarrer le service.

1. Une copie appartenant à un ticket terminal est supprimée avant le premier cycle de traitement, même si le ticket a perdu son étiquette de routage.
2. Une copie de ticket non terminal est conservée.
3. Une copie dont la propriété ne correspond pas au ticket est conservée et un avertissement est émis. Le service traite les autres copies et commence le sondage.

### US2 — Démarrer malgré un échec de lecture (P1)

Si la lecture des tickets terminaux échoue, l’opérateur reçoit un avertissement et le service commence son sondage normal.

**Test indépendant** — Préparer une copie terminale, provoquer l’échec de la liste des tickets terminaux et vérifier que le premier cycle peut lancer un ticket éligible.

### Cas limites

- Un ticket terminal sans copie est ignoré lors du nettoyage.
- Une lecture incomplète est un échec de lecture. Les résultats partiels ne déclenchent aucune suppression.

## Exigences

### Exigences fonctionnelles

- **FR-001** Après validation de la configuration et avant le premier sondage, le service DOIT lire les tickets des états terminaux du dépôt configuré, indépendamment de leur étiquette de routage.
- **FR-002** Le service DOIT nettoyer uniquement les copies correspondant aux tickets confirmés terminaux par une lecture réussie. Il DOIT utiliser le contrôle existant du chemin et du propriétaire de la copie. Si le nettoyage d’une copie échoue, il DOIT émettre un avertissement et continuer avec les autres tickets.
- **FR-003** Si la lecture terminale échoue, le service DOIT émettre un avertissement, conserver les copies et poursuivre le démarrage.

### Entités

- **Ticket** — Identité et état fournis par le gestionnaire dans le périmètre configuré.
- **Copie de travail** — Répertoire attribué à un ticket, avec preuve de propriété.

## Critères de réussite

- **SC-001** Au premier sondage, les copies terminales dont le nettoyage a réussi ont disparu. Les copies non terminales et celles refusées par les contrôles de sécurité sont présentes.
- **SC-002** En cas d’échec de lecture, aucune copie n’est supprimée par le nettoyage initial, un avertissement est visible et le premier sondage a lieu.

## Hypothèses

- Le nettoyage initial est tenté une fois par démarrage et porte sur la racine des copies configurée au démarrage.
