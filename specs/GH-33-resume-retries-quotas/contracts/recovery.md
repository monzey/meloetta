# Contrat d’exploitation de la reprise

L’état local est conservé dans un fichier privé `.meloetta-recovery*.json` sous la racine des copies. Un chemin de workflow distingue les instances qui partagent cette racine. Le service reprend en utilisant le même chemin de workflow et la même racine. Le stockage appartient à une seule instance. L’instantané contient les seules références utiles à la reprise. Les prompts, jetons et données du tableau de bord restent en dehors du fichier.

Les échéances UTC futures deviennent des délais monotones et celles dépassées sont traitées dès que la planification le permet. Le périmètre de suivi et l’identité sont vérifiés avant de réutiliser le contexte. Un changement de racine définit un nouvel emplacement de stockage. La reprise utilise une copie compatible avec la configuration courante. Une priorité de publication ne se substitue jamais aux vérifications courantes de l’adaptateur.

Les diagnostics signalent la restauration d’une relance ou d’un quota, l’abandon d’un contexte, une erreur temporaire de validation et les erreurs de stockage. Des données absentes ou inutilisables laissent le tracker et les copies existantes assurer la reprise standard.
