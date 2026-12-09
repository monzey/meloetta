# Données — GH-7

| Entité existante | Données et rôle |
| --- | --- |
| Ticket | Identifiant stable pour le contrôle de propriété, identifiant lisible pour la clé de copie et état normalisé pour la décision de nettoyage. |
| Configuration du gestionnaire | Dépôt configuré et états actifs ou terminaux. Le profil GitHub utilise `open` et `closed`. |
| Copie de travail | Dossier sous la racine configurée, avec un marqueur associant la copie à l’identifiant stable du ticket. Le nettoyage existant valide le chemin et la propriété avant de supprimer la copie. |

Après une lecture réussie, une copie terminale valide passe de présente à supprimée. Une copie absente est ignorée. La liste en mémoire ne modifie aucun ticket ni format de stockage.
