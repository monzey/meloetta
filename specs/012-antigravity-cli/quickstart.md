# Validation — Ticket Antigravity de test

## Automatisée

Depuis la racine du dépôt, exécuter `devenv shell -- cargo test --locked`. Les cibles `antigravity_contract`, `workflow` et `orchestration` couvrent le transport, le précontrôle, la remise et l’isolation des métriques.

## Avec un CLI authentifié

1. Depuis le compte OS qui lance Meloetta, installer Antigravity et ouvrir `agy` en mode interactif pour l’authentifier. Vérifier le [mode headless](https://antigravity.google/docs/cli/headless/) avec un prompt de test.
2. Créer un ticket ouvert dans un dépôt de test avec une étiquette réservée à cette recette. Préparer un workflow de test utilisant cette étiquette, une racine de copies dédiée, les réglages du [contrat](contracts/workflow.md) et le jeton du tracker référencé par variable. Omettre `github_publish`. Utiliser un prompt demandant la création d’un fichier inoffensif `antigravity-smoke.txt` contenant l’identifiant du ticket.
3. Lancer `meloetta --workflow /chemin/vers/WORKFLOW-test.md`. Attendre `session_started` puis la remise locale dans le journal. Vérifier le fichier et son contenu dans la copie. Garder le ticket ouvert et étiqueté. Observer plusieurs sondages, puis redémarrer le service et vérifier l’absence de nouveau lancement.
4. Arrêter le service, ajouter une ligne de contrôle au fichier, puis retirer uniquement `.git/meloetta-local-handoff` de la copie. Modifier le prompt de test pour demander d’ajouter une ligne à la suite et redémarrer. Vérifier que les deux lignes précédentes sont présentes et que la copie est remise de nouveau.
5. Pour vérifier le refus, réarmer cette copie et demander une action inoffensive configurée sur Ask par la politique du CLI. Vérifier que la tentative indique le refus et que la copie ne porte pas le marqueur de remise. Rétablir les réglages de test après l’essai.
