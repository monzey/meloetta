# Spécification GH-65 — Lisibilité du tableau de bord

**Date** — 2026-12-11  
**Statut** — Prête pour la planification

## Scénarios et validation

### US1 — Lire les valeurs et leur précision (P1)

L’opérateur lit les durées, les tokens et l’âge des événements sans convertir les unités.

1. Un cumul de 3 842 s s’affiche comme « 1 h 04 min » et une relance dans 185 s comme « Dans 3 min 05 s ». Les infobulles donnent respectivement 3 842 s et 185 s.
2. Un total de 1 248 930 tokens s’affiche comme « 1,25 M ». Les trois types de compteurs donnent leur valeur entière au survol.
3. Un événement survenu trois minutes plus tôt s’affiche comme « il y a 3 min » avec son horodatage complet. Le nombre de tours s’accorde avec la valeur.

### US2 — Repérer la charge et la consommation (P2)

L’opérateur identifie les files et compare les agents avant d’ouvrir un ticket.

1. Le haut de page indique le nombre de tentatives actives, de relances, de tickets suivis, de PR prêtes et d’échecs.
2. Avec des volumes d’entrée et de sortie différents, le rapport des segments correspond au rapport des compteurs globaux et de chaque agent. La légende nomme chaque mesure.
3. Avec deux agents de consommation différente, les barres expriment leur part du total de tokens sur une même échelle.

### US3 — Lire le statut, l’activité et les changements (P3)

L’opérateur repère l’agent, la phase, le résultat et l’état de la CI, puis inspecte le détail d’un ticket.

1. Une tentative en remise en revue et un ticket dont la CI a échoué affichent des badges aux libellés distincts. La connexion affiche « En direct » avec une pastille animée quand le flux est actif.
2. Les cartes et le panneau présentent l’identité du ticket, les badges et l’activité dans des blocs distincts. Les liens, le dernier compte rendu, la timeline et l’aperçu Git restent accessibles.
3. Un fichier comptant 42 ajouts et 8 suppressions affiche ses nombres et une mini-barre composée à 84 % d’ajouts et à 16 % de suppressions.

### Cas limites

- Une durée négative est ramenée à zéro. Une relance arrivée à échéance signale cet état. La date de l’échéance reste disponible.
- Les compteurs de tokens absents restent distincts de zéro. Une répartition inconnue ou entièrement nulle et un profil Git sans changements chiffrés ne produisent aucun segment coloré.
- Les dates futures et les dates passées antérieures à hier restent lisibles en date absolue. « Hier » suit le calendrier local. Pendant la première heure, le temps écoulé reste exprimé en minutes même après minuit.
- Les titres, chemins et activités longs restent lisibles à 320 px. Les libellés portent le sens des couleurs. La préférence de réduction des animations est respectée.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Les durées s’expriment en secondes sous une minute, en minutes et secondes sous une heure, en heures et minutes sous un jour, puis en jours et heures. Le nombre de secondes avant compactage est consultable.
- **FR-002** — Les tokens s’affichent en entier sous 1 000, en milliers jusqu’à 999 999 et en millions à partir de 1 000 000, avec une virgule décimale et la valeur entière consultable.
- **FR-003** — Les dates récentes s’affichent en relatif, avec l’horodatage complet et son identifiant temporel ISO. Les libellés numériques emploient le singulier et le pluriel appropriés.
- **FR-004** — Le résumé reprend les compteurs des files et des tickets suivis. Il compte les PR prêtes et les échecs parmi les derniers résultats des tickets suivis. Un échec définitif ou avec relance compte comme un échec.
- **FR-005** — La répartition globale et par agent montre l’entrée et la sortie. Une comparaison par agent emploie la part du total de tokens déclaré, indépendamment de la répartition entrée/sortie.
- **FR-006** — Les agents, phases, résultats, états CI et états de connexion ont des badges lisibles. Seule la connexion en direct anime sa pastille, sauf si l’utilisateur demande moins d’animations.
- **FR-007** — Les cartes et le détail hiérarchisent les informations et conservent les contenus et liens existants. L’aperçu Git ajoute une répartition proportionnelle aux nombres d’ajouts et de suppressions.
- **FR-008** — L’interface de suivi conserve un thème sombre lisible et un rendu sans débordement horizontal à partir de 320 px. Les indicateurs restent compréhensibles sans distinction des couleurs.

### Entités

- Instantané de suivi, files et résultats de tickets, métriques globales et par agent.
- Détail du ticket, activité courante, timeline, compte rendu, fichiers et compteurs Git.

## Critères de réussite

- **SC-001** — Tous les formats des scénarios US1 et les transitions d’unités prévues sont vérifiables à partir d’exemples déterministes.
- **SC-002** — Sur un instantané représentatif, les cinq compteurs et les parts d’usage correspondent aux données affichées.
- **SC-003** — À 320 px et sur grand écran, un opérateur peut lire les statuts, déplier un ticket et retrouver ses liens, son activité et le volume des changements par fichier.

## Hypothèses et périmètre

Le tableau de bord utilise les données existantes de l’orchestrateur. Le ticket couvre la présentation facultative de Symphony [§13.4](../../SPEC.md#134-optional-human-readable-status-surface) et préserve [§13.3](../../SPEC.md#133-runtime-snapshot--monitoring-interface-optional-but-recommended) et [§13.5](../../SPEC.md#135-session-metrics-and-token-accounting) pour les instantanés, les compteurs et les cumuls de durée. Le service, sa projection et les échanges d’état restent hors périmètre.
