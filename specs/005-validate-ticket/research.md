# Décisions GH-16

- Le service expose un outil dynamique limité à la suite administrée. Le code du ticket est exécuté par un lanceur approuvé, dans un environnement isolé avec sa propre boucle locale et des dépendances hors ligne. Autoriser le réseau des commandes Codex élargirait leur périmètre à toutes les commandes du tour.
- La validation porte sur le commit préparé. Le lanceur de recette extrait le SHA dans une copie jetable. Une réussite ne couvre qu’un SHA et une tentative. L’attestation de réussite reste en mémoire tant que le tour peut publier.
- Les codes distincts du lanceur séparent un échec ordinaire d’un empêchement de l’environnement. Un délai dépassé ou un lanceur indisponible relève de l’empêchement. Cette décision évite de déduire la cause depuis les textes produits par les tests.
- La suspension est un marqueur dans la racine des copies, à côté de la copie du ticket. Elle résiste au redémarrage. L’opérateur retire le marqueur par une commande ciblée. Le cycle n’écrit pas dans le tracker pour modifier le routage.
