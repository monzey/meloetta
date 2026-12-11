# Validation — Dossiers Spec Kit par ticket

Exécuter depuis la racine du dépôt avec Bash, Git et Cargo disponibles.

```bash
devenv shell -- cargo test --locked --test speckit
```

Le test prépare deux copies du même commit et lance GH-49 et GH-50 en parallèle.
Vérifier que le préfixe est distinct et qu’un changement de titre et de slug
conserve le dossier et les documents. Exercer ensuite la résolution sur la branche
Meloetta, en HEAD détaché et avec un dossier historique explicitement sélectionné.
Le test vérifie aussi le refus d’une sélection incohérente ou ambiguë.

```bash
devenv shell -- cargo test --locked
```
