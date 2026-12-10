# Modèle — Antigravity CLI

- **Sélection du moteur** — `codex` ou `antigravity`. Valeur par défaut `codex`. L’exécutable Antigravity est un nom dans le PATH ou un chemin absolu exécutable. Son délai de tentative est strictement positif. Un délai d’inactivité négatif ou nul désactive la détection.
- **Événements de session** — Identifiant de tentative et activité. Un événement de démarrage peut fournir l’identifiant de conversation. Les compteurs propres à Codex sont indisponibles pour Antigravity.
- **Remise locale** — Présence d’un fichier `.git/meloetta-local-handoff` dans une copie appartenant au ticket. Une tentative terminée avec succès crée le fichier. L’admission reste suspendue tant qu’il existe. La suppression explicite du fichier réautorise la tentative. Le nettoyage des copies terminales conserve son cycle de vie existant.
