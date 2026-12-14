# Données GH-104

| Entité | Champs et contraintes |
|---|---|
| Réglages | Dépôt du tracker, clone source local, base de publication et dépôt de publication facultatif au format `owner/repo`. Une valeur absente utilise le tracker. Comparaison des dépôts sans distinction de casse. |
| Identité d’issue | Dépôt du tracker et numéro GitHub positif. Le lien complet figure en tête de la section de publication. |
| Identité de PR | Dépôt de publication, branche de base, branche de travail, numéro de PR et SHA suivi. Cette identité et l’origine de l’issue sont revérifiées avant une opération de revue. |
| Reprise | L’enregistrement associe le contexte de revue aux réglages de publication et au tracker. Une destination différente invalide le contexte de revue existant. |
