# Recette du MVP

Les commandes ci-dessous sont celles à exécuter après implémentation.

## Validation locale

Sur Linux avec devenv installé, depuis un checkout de Meloetta, entrer dans le shell puis valider
le paquet verrouillé. La suite ordinaire fonctionne sans jeton et sans exécution d’un agent réel.

```sh
devenv shell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

| Vérification | Résultat attendu |
| --- | --- |
| Workflow valide, absent ou invalide | Configuration effective correcte ou arrêt avant tout lancement avec explication. |
| Deux tickets éligibles et un exclu sur trois cycles | Sélection prioritaire, créneau unique, aucune session dupliquée. |
| Deux échecs transitoires, une fin normale et un échec permanent | Délais attendus à l’horloge de test, relecture ciblée et reprise de la copie. Après l’échec permanent, aucun nouveau lancement sur trois cycles. |
| Retrait terminal, retrait non terminal et relecture indisponible | Arrêt confirmé puis nettoyage, arrêt confirmé avec conservation, ou maintien de la session selon le cas. |
| Échec de nettoyage après arrêt terminal | Le créneau est libre pour un autre ticket. À la rééligibilité du ticket concerné, aucun lancement tant que le nettoyage échoue, puis préparation d’une copie neuve si le nettoyage réussit. |
| Clone interrompu, chemin invalide ou lien symbolique | Échec sans lancement et sans suppression hors de la racine. |
| Événements et protocole simulé | Corrélation par ticket, tentative et session. Les secrets fournis au test sont absents des journaux et du processus agent. |

## Recette réelle volontaire

1. Préparer un dépôt GitHub de test avec Issues activé et une copie locale du même dépôt avec
   un commit courant. Préparer un jeton limité à la lecture des Issues de ce seul dépôt et une
   installation Codex CLI 0.174.0 authentifiée avec son profil dédié. Fournir
   `MELOETTA_GITHUB_TOKEN` depuis le mécanisme de secrets de la session.
2. Enregistrer un `WORKFLOW.md` de recette sur le modèle du
   [contrat de configuration](contracts/configuration.md), avec les chemins absolus dédiés.
   Créer un ticket demandant une modification bénigne et vérifiable sur un fichier de test,
   puis lui attribuer l’étiquette de routage du workflow.
3. Depuis `devenv shell`, lancer `cargo run --locked -- --workflow /chemin/WORKFLOW.md`.
   Observer la prise en charge dès la première lecture réussie avec un créneau libre et les
   identifiants corrélés. Vérifier la modification dans la copie et comparer l’état du dépôt
   source à son état avant la recette.
4. Capturer la preuve du changement avant de fermer le ticket nominal. Vérifier le nettoyage
   après confirmation de la fermeture.
5. Pour la recette de retrait, utiliser un autre ticket dont la tâche bénigne maintient le tour
   actif au-delà du prochain cycle de lecture. Attendre le journal de démarrage et vérifier que
   le tour est encore actif au moment de fermer le ticket. Vérifier dans les journaux que
   le retrait confirmé déclenche l’arrêt et que la fin effective précède la libération du
   créneau et le nettoyage de la copie. Vérifier qu’aucune relance ne démarre. Si le tour
   finit avant la prise en compte du retrait, refaire l’essai.
6. Rejouer l’essai avec un nouveau ticket actif en retirant l’étiquette de routage. Vérifier le
   même ordre de retrait, d’arrêt et de libération du créneau, l’absence de relance et la conservation de la copie.
   Arrêter le service et consigner les résultats des trois essais.
