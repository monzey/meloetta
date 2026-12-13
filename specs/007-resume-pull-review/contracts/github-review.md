# Contrat — Revue GitHub

La section facultative github_publish.review contient label (un label requis du tracker) et workflow (le fichier de CI GitHub Actions). Le dépôt, le numéro du ticket, la branche, la base et les accès proviennent du contexte hôte. Les outils sont liés au thread et au tour actifs.

| Outil | Entrée | Résultat |
| --- | --- | --- |
| github_review_feedback | Objet vide | Lien de PR, SHA, état brouillon, indicateur `publication_verified` (section de publication à jour), commentaires, revues, fils non résolus avec positions et [diagnostic CI](../../GH-77-ci-failure-logs/contracts/ci-feedback.md). PR nulle lors d’un premier passage. |
| github_publish | Contrat de publication existant | PR vérifiée pour le SHA. En mode revue, la création se fait en brouillon. La publication seule ne termine pas le travail. Si la CI est en cours, une tentative peut se terminer et la reprise suit le délai de relance existant. |
| github_handoff | Objet contenant uniquement commit, SHA complet du HEAD | Lien de PR après confirmation de la CI, de l’état prêt et de l’absence du label. |

Les erreurs indiquent l’étape, notamment find_pr, read_pr, feedback, ci, ready_pr ou remove_label. Une PR hors périmètre, ambiguë, fermée ou fusionnée bloque les opérations. Le rejeu de github_handoff relit l’état distant et ne pousse aucun commit. Les commentaires renvoyés proviennent de GitHub et constituent des données de revue.
