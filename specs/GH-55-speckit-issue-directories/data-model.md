# Modèle — Sélection Spec Kit

- **Ticket** — identifiant `GH-N`, où `N` est le numéro GitHub positif en décimal.
  La branche de publication peut fournir le même identifiant.
- **Dossier de ticket** — chemin `specs/GH-N-<slug>/`, avec zéro ou une
  correspondance par ticket. Le slug est choisi à la création. Une reprise conserve
  le chemin trouvé et écrit le document de départ seulement s’il manque.
- **Sélection locale** — `.specify/feature.json` mémorise le chemin du dossier pour
  la copie. Le chemin explicite de la session peut sélectionner un dossier historique.
