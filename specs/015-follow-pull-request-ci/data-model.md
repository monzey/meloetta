# Modèle — Suivre la CI des PR

- **Publication vérifiée** — Numéro et lien de PR, SHA Git complet. La configuration active fournit le dépôt, la base, le label et le workflow. Un changement de configuration de publication invalide le suivi précédent.
- **Observation** — État `unknown`, `pending`, `success` ou `failed`, horodatage RFC 3339 dans la projection et lien public facultatif du run. Une observation d’une autre PR ou d’un autre SHA remplace le contexte et efface l’ancienne CI.
- **Suivi en attente** — Réservation unique par ticket, date de prochain contrôle et nombre d’erreurs consécutives. Aucune association à un créneau agent. Une lecture temporairement impossible conserve la dernière observation.
- **Reprise après échec** — SHA Git complet et lien public du run en échec, associés à la relance et à ses reports éventuels.

Un succès confirmé passe en revue, un échec définitif programme une reprise et un changement de SHA rend le suivi précédent caduc. Une PR fermée ou hors périmètre bloque la remise. Le retrait d’éligibilité suit la politique ordinaire des relances.
