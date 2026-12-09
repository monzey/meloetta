# Spécification — Suivre les métriques des sessions Codex

**Branche** — `GH-11`
**Création** — 2026-12-09
**Statut** — Validée pour la planification
**Entrée** — GH-11, [Symphony §4.1.6, §4.1.8, §7.3, §13.1, §13.5 et §17.5–17.6](../../SPEC.md)

## Scénarios utilisateur et tests

### US1 — Observer la consommation de tokens (P1)

L’opérateur suit les tokens d’entrée, de sortie et totaux consommés par les tentatives du service.

**Test indépendant** — Simuler des totaux absolus répétés puis croissants sur deux tours d’un même fil, puis des totaux sur une nouvelle tentative.

1. Un total répété, y compris via deux formes d’événement, laisse le cumul identique. Un total supérieur ajoute l’écart depuis la valeur maximale déjà comptabilisée pour ce compteur.
2. Un changement de tour conserve les compteurs du fil. Une nouvelle tentative compte les totaux de son propre fil à partir de zéro, même pour le même ticket.
3. Les nombres partiels mettent à jour uniquement les compteurs présents et valides. Une valeur inférieure ne réduit aucun total et le retour à une valeur déjà observée n’ajoute rien.

### US2 — Observer la durée et les limites de débit (P1)

L’opérateur suit le temps cumulé des tentatives et consulte la dernière limite de débit remontée par Codex.

**Test indépendant** — Simuler une tentative terminée, une tentative annulée et deux événements distincts de limite de débit, avec une horloge contrôlée.

1. Le cumul présenté en cours de tentative comprend son temps écoulé et celui des tentatives terminées.
2. Une fin normale, un échec ou une annulation ajoute la durée de la tentative une seule fois.
3. Une nouvelle information de limite de débit remplace la précédente. Le service conserve cette valeur entre les tentatives.

### Cas limites

- Une notification de consommation du dernier tour seul ou une carte de consommation de sens indéterminé laisse les compteurs inchangés.
- Un compteur absent, négatif ou invalide laisse sa dernière valeur valide intacte. Une limite absente ou nulle laisse intacte la dernière limite disponible.
- Un événement associé à une tentative déjà terminée ne modifie aucun agrégat.

## Exigences

### Exigences fonctionnelles

- **FR-001** Le service DOIT remonter les compteurs absolus d’entrée, de sortie et totaux du fil actif, à partir des notifications cumulatives ou d’un total explicite dans un événement de comptage. Il DOIT reconnaître les noms de champs usuels et ignorer la consommation du dernier tour seul et les données de consommation de sens indéterminé.
- **FR-002** Le service DOIT additionner les écarts positifs de chaque compteur par fil et conserver la référence la plus élevée sur ses différents tours. Une tentative terminée ne peut plus modifier les métriques.
- **FR-003** Le service DOIT cumuler une seule fois la durée de chaque tentative, du lancement à la fin du worker, y compris en cas d’échec ou d’annulation. Toute présentation pendant une tentative DOIT inclure le temps écoulé depuis son lancement.
- **FR-004** Le service DOIT retenir la dernière information de limite de débit disponible, y compris lorsqu’elle arrive sans compteur de tokens.
- **FR-005** Le service DOIT rendre le résultat observable dans ses journaux structurés existants, avec le contexte du ticket et de la session lorsque disponible, sans serveur HTTP.

### Entités

- **Tentative** — Exécution associée à un ticket, avec une durée et, dès son ouverture, un fil Codex qui peut couvrir plusieurs tours.
- **Métriques du service** — Totaux des trois compteurs de tokens, durée des tentatives terminées et dernière information de limite de débit.

## Critères de réussite

- **SC-001** Des totaux successifs de 12, 12, 8 et 15 tokens pour un même champ du même fil donnent 15 tokens. Une nouvelle tentative qui annonce 4 tokens porte ce champ à 19.
- **SC-002** Après une tentative terminée en 2 secondes, les métriques affichent 3 secondes quand la tentative suivante est active depuis 1 seconde, puis 5 secondes si elle est annulée après 3 secondes.
- **SC-003** Après deux notifications de limite de débit et une mise à jour sans limite, la valeur visible correspond à la deuxième notification. Les scénarios sont vérifiables avec des événements simulés.

## Hypothèses

- Les agrégats vivent en mémoire pendant la vie du service. Le lancement englobe la préparation de la copie de travail et la fin inclut l’arrêt du worker.
- Chaque tentative du profil actuel ouvre un nouveau fil Codex éphémère. Le nombre de tours peut varier par tentative.
