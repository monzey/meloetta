# État et transitions

- La demande d’arrêt est booléenne et monotone pour la durée du processus.
- L’orchestrateur passe de la planification normale au drain une seule fois.
  Il spécifie alors, à chaque fin de tour éligible, que la tentative doit
  terminer sa session.
- La confirmation publique contient `draining` (booléen) et, dans l’accusé de
  réception, `active_attempts` (entier supérieur ou égal à zéro). Ce compte
  inclut toutes les tentatives encore suivies, même après un changement de
  périmètre du tracker.
- L’état de reprise garde les relances échues et les suivis de CI existants.
  Le drain termine à zéro tentative ou cède la priorité à l’arrêt immédiat.
