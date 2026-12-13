# Recherche GH-78

## Préparation des exécutables

**Choix** — Créer des liens symboliques vers les scripts versionnés en mode exécutable. Les adaptateurs conservent le chemin absolu du lien jusqu’à l’appel de lancement, ce qui garde la couverture des noms avec espaces. Les scripts lisent et écrivent dans le répertoire de travail de leur scénario. Le hook Git place son marqueur près du lien.

**Motif** — Le test n’ouvre plus l’inode exécutable en écriture. Un processus créé en parallèle ne peut donc plus hériter d’un descripteur d’écriture sur cet inode.

**Options examinées** — Le lancement direct du fichier versionné perd la couverture des noms d’exécutables contenant un espace. Une copie écrite une seule fois ou un renommage peuvent conserver le même inode qu’un descripteur hérité. Une synchronisation des écritures et lancements imposerait de coordonner les autres créations de processus.

## Autres cibles

- `github_contract` copie aussi deux fixtures exécutables pour les tests de publication. Les liens suppriment la même cause dans ces scénarios.
- Codex passe un script versionné à Bash. Claude lance déjà une fixture exécutable versionnée.
- `workspace` écrit un hook pour détecter son exécution accidentelle. Une fixture versionnée garantit que ce détecteur ne dépend pas d’un script fraîchement écrit.
- Le test de rechargement dans `orchestration` vérifie les permissions d’un chemin de test et exécute ensuite un agent simulé. Il ne lance jamais le fichier créé. Les tests de prévalidation dans `src/main.rs` vérifient des fichiers volontairement non exécutables.

## Classification des échecs au lancement

**Choix** — Corriger la cause dans les tests et conserver la classification des adaptateurs. Les erreurs signalées viennent d’une écriture sur les doubles au sein des tests. Un rejeu masquerait cette course, et une classification transitoire modifierait la politique de relance en production pour un cas non établi par le ticket.
