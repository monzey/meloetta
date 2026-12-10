# Modèle — Métriques de tous les agents

- **Mesure de tokens** — Trois « entiers non signés facultatifs ». Chaque champ absent reste inconnu. Zéro est une mesure valide.
- **Tentative** — Clé, agent, instant de lancement monotone et dernière mesure maximale par compteur. À la fin du worker, sa durée rejoint une seule fois le cumul de son agent.
- **Cumul d’agent** — Trois compteurs entiers initialisés à zéro et durée des tentatives closes, complétée lors de la lecture par la durée de sa tentative active.
- **Cumul global** — Somme des cumuls d’agents. Le cumul Codex historique correspond à l’entrée Codex, ou à des zéros en son absence.
