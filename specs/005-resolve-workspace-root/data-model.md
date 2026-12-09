# Modèle des chemins locaux GH-10

| Élément | Données et contraintes |
| --- | --- |
| Workflow sélectionné | Le dossier de l’entrée de fichier sélectionnée fournit la base absolue d’une racine relative. |
| `workspace.root` | Chemin local requis et non vide. Après expansion, il est absolu. Les contrôles existants refusent notamment `..`, les liens, le chevauchement et l’écriture par d’autres utilisateurs. |
| `workspace.source` | Chemin local requis et non vide. Après expansion, un chemin relatif reste relatif au répertoire courant. Le gestionnaire vérifie le dépôt et son commit courant. |

Le chargement convertit les deux chemins configurés en chemins effectifs. Le gestionnaire
d’espaces valide la racine et le dépôt, puis prépare les répertoires propres à chaque ticket.
