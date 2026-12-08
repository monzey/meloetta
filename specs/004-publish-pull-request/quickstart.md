# Validation locale — Publier une pull request

Depuis la racine du dépôt, disposer de Git, Bash et de la chaîne Rust configurée par devenv. Le backend de test emploie un dépôt bare temporaire et un transport REST simulé. Les tests utilisent des jetons factices.

```sh
devenv shell -- cargo test --locked publish
devenv shell -- cargo test --locked
devenv shell -- cargo fmt --all -- --check
```

- Sans appel, le tour se termine sans requête GitHub ni branche dédiée.
- Avec appel, vérifier le SHA de la branche, le lien et le texte de la PR et l'issue inchangée.
- Après un échec de création, vérifier que le push existe et que l'appel suivant crée une seule PR. Une troisième demande renvoie le même lien.
- Après un échec de mise à jour, vérifier que le nouveau SHA est sur la même branche. L'appel suivant actualise les vérifications dans la même PR et préserve les notes de revue.
- Une note ajoutée pendant le push est conservée. Une PR qui a changé de base depuis la première lecture est refusée avant toute mise à jour de la description.
- Une description dont le champ n'est pas lisible bloque la mise à jour. Une description explicitement `null` peut recevoir les informations de revue.
- Une PR dont le SHA diffère du commit validé ne confirme pas la remise. Si l'écart apparaît à la relecture, la description reste intacte.
- Une publication réussie termine la tentative, même si l'app-server ferme son entrée ou quitte en erreur avant de recevoir le lien.
- Dans un même tour, une demande peut reprendre après un échec de création. Un appel de plus après le succès est refusé sans requête GitHub.
- Les appels hors session et les destinations hors périmètre échouent sans écriture.
