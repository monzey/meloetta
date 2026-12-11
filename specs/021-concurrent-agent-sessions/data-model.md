# Modèle de données — GH-9

| Entité | Données et règles |
| --- | --- |
| Plafonds | Un plafond global strictement positif, par défaut 10. Les plafonds par état sont des entiers strictement positifs avec une clé insensible aux espaces périphériques et à la casse. Les entrées invalides sont ignorées et la plus petite valeur valide départage les clés équivalentes. |
| Tentative | Une clé unique, un ticket stable, une copie, un contrôleur d’arrêt et la dernière observation du ticket. Une tentative en préparation ou en arrêt occupe encore un créneau global. |
| Relance | Une entrée par ticket avec échéance, motif et contexte de reprise. Elle réserve le ticket et ne consomme aucun créneau actif. |

Une admission crée la tentative avant l’exécution. La réconciliation met à jour son état.
Seule la notification de fin correspondante retire la tentative. Selon l’issue, le ticket est
libéré, bloqué ou réservé pour une relance.
