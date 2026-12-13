# Modèle GH-99

- **Tour Antigravity** : diagnostic (texte ou erreur structurée), résultat et erreurs d’outil d’une même exécution. Pas de persistance nouvelle.
- **Signal de quota** : formule déjà reconnue (`individual quota reached`, `quota exhausted`, `quota has been exhausted`, `quota_exhausted`, ou erreur structurée de quota). Échéance facultative, durée « Resets in » ajoutée à l’instant de lecture. Absente ou illisible : quota sans date.
- **Refus headless** : `permission_denied`, soft-refus (`soft-denied` ou `soft-denying`), ou les autres formules de permission déjà reconnues. Distinct de l’authentification et d’une erreur d’outil sans refus.
- **Priorité du tour** :
  1. Authentification reconnue : échec définitif, même si un quota est aussi présent.
  2. Quota explicite coexistant avec un refus headless : quota épuisé, échéance du signal de quota.
  3. Refus headless seul : échec définitif de permission.
  4. Erreur d’outil sans refus : échec temporaire, même si son texte contient une formule de quota.
- **Reprise** : entité existante. Un quota suspend l’agent jusqu’à l’échéance ou le délai de vérification, puis le ticket continue sur le prochain agent disponible dans la même copie, avec un délai de relance nul.
