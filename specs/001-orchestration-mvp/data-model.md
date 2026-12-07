# Modèle de données

| Entité | Identité et données | Règles |
| --- | --- | --- |
| Ticket | ID immuable du fournisseur, identifiant lisible stable, titre, description, état, étiquettes, priorité facultative, dates, indication de routage et références normalisées Symphony | ID, identifiant, titre et état non vides. Étiquettes normalisées. Trier par priorité 1–4, ancienneté, identifiant. Les dates absentes passent après les dates connues. |
| Workflow | Chemin absolu, configuration effective et modèle de prompt | Valider au démarrage. Comparer les états normalisés. Le mode, les états actifs et terminaux et la racine d’espace sont vérifiés avant tout lancement. |
| Espace de travail | ID du ticket, clé dérivée de son identifiant, chemin absolu, identité du dépôt source | Un seul espace prêt par ticket. Le chemin doit rester sous la racine réelle. Un clone partiel n’est jamais considéré prêt. |
| Tentative | Clé unique au processus, ID du ticket, numéro de tentative, espace, état, identifiant de session optionnel | Une tentative réserve le créneau dès la préparation. Les événements d’une tentative remplacée sont ignorés. |
| Relance | ID du ticket, numéro, échéance monotone, motif, classe échec ou continuation | Une entrée par ticket. Une échéance arrivée impose une relecture ciblée. Le ticket reste réservé pendant l’attente. |

## Transitions

- **Disponible → Préparation → En cours** après la sélection et la validation de la copie.
  La préparation occupe le créneau et peut être annulée si le ticket sort du périmètre.
- **En cours → Arrêt en cours** lorsqu’une lecture réussie confirme le retrait. Le créneau est rendu
  après la confirmation de fin. Nettoyer uniquement pour un état terminal confirmé.
- **Préparation ou En cours → Relance attendue** après un échec transitoire, ou après la fin
  normale d’une tentative. La continuation normale attend 1 s. Les échecs suivent
  `min(10 s × 2^(n−1), plafond)`. Effectuer le calcul sans débordement.
- **Relance attendue → Préparation** si l’échéance est atteinte, la relecture confirme le routage
  et le créneau est libre. En cas de créneau occupé ou d’erreur temporaire de lecture, reporter
  selon le plafond de relance. Un ticket explicitement absent ou inéligible libère sa réservation.
- **Relance attendue → Libéré** si la relecture ciblée à l’échéance confirme un retrait.
  Les cycles ordinaires ne relisent pas les tickets seulement en attente. En cas d’état terminal,
  annuler la relance et nettoyer la copie avant toute nouvelle sélection du ticket.
- **Espace prêt → Nettoyage en attente** si une suppression terminale échoue. Journaliser le
  motif et mémoriser l’état pour le ticket. Le créneau est libre dès la fin effective de la
  tentative. Si le ticket redevient éligible, retenter le nettoyage. Un succès ou une absence
  vérifiée de la copie permet de préparer une nouvelle copie. Un nouvel échec bloque le lancement.
- **Préparation ou En cours → Bloqué jusqu’au redémarrage** en cas d’échec permanent. Le service
  conserve le motif et l’ID du ticket en mémoire, libère le créneau après la fin effective de la
  tentative et préserve toute copie prête. L’ID bloqué est exclu des candidats.
- Une erreur de lecture de la liste des tickets empêche la sélection sur ce cycle. Une erreur
  de relecture conserve la dernière observation et la session en cours. Les états terminaux,
  inactifs et inconnus restent distincts.
