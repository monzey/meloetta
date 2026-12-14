# Décisions GH-104

- **Destination effective** — Le workflow indique le dépôt de publication. Utiliser le tracker comme valeur de repli maintient la compatibilité. Déduire la destination de `origin` rendrait le résultat dépendant de la configuration du clone.
- **Identité dans un dépôt commun** — La branche d’une publication interdépôts inclut le tracker et le numéro. Le lien dans la section de publication confirme l’origine à la lecture. Utiliser seulement le lien protégerait la PR mais empêcherait les branches concurrentes de deux tickets homonymes.
- **Accès** — Le jeton de lecture du tracker continue à lire les tickets. Le jeton de publication existant garde les écritures et doit avoir les droits correspondants dans chaque dépôt. Un troisième jeton ajouterait une configuration en dehors du besoin.
- **Reprise** — Le contexte enregistré contient déjà le tracker et les réglages de publication. Étendre ces réglages permet de comparer la destination effective sans migrer les anciens enregistrements.
