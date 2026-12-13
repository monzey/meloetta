# Choix GH-68

- Garder le diagnostic séparé du code d’issue dans le résultat de l’agent. Un événement d’activité seul risquerait de prendre la cause d’une erreur récupérée ou du mauvais tour.
- Expurger les valeurs effectives dès l’extraction et avant de composer des résumés. La détection des formats usuels reste utile pour les autres secrets. Le checkout ne comporte pas d’intégration de notification.
- Utiliser la projection en mémoire du dernier résultat et le champ prévu par Symphony. Une persistance supplémentaire n’est pas nécessaire pour cette consultation.
