# Recette GH-8

Depuis la racine du dépôt, disposer de Git et de l’environnement Rust du projet.

```sh
devenv shell -- cargo test --locked --no-run
devenv shell -- cargo test --locked --test workflow codex_stall_timeout
devenv shell -- cargo test --locked --test codex_contract
devenv shell -- cargo test --locked --test orchestration stall
devenv shell -- cargo test --locked
```

Le premier contrôle vérifie la valeur par défaut, le chargement des entiers signés et le refus
d’une valeur non entière. Le contrat Codex vérifie les événements d’activité en initialisation
et en cours de tour ainsi que le délai de réponse existant. Les tests d’orchestration contrôlent
le seuil initial, son report sur activité, l’absence d’arrêt à seuil non positif et la prise en
compte de la fin effective avant toute relance.

La suite Cargo complète inclut la cible `github_contract` qui ouvre un socket TCP local.
Si seul ce test est empêché par le bac à sable, exécuter toutes les autres cibles et reporter
cette cible à la CI de la PR brouillon.
