# États de la copie

| État | Condition | Transition |
| --- | --- | --- |
| Absente | Aucun répertoire de ticket | Création d’un clone provisoire sous la racine |
| Provisoire | Clone en cours de préparation | Checkout local habituel ou synchronisation de la base distante |
| Préparée | Révision initiale sélectionnée | Renommage, hook de création et marqueur de propriétaire |
| Existante | Répertoire et propriétaire valides | Réutilisation directe et hook de tentative |
| Synchronisation échouée | Opération de préparation en erreur | Suppression du provisoire et mise en attente avec backoff |

La référence de départ distante est attachée au clone créé. Les copies historiques sans cette référence conservent les règles existantes de comparaison Git. Aucun nouvel état de configuration ou de publication n’est persisté.
