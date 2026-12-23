# Plan GH-113
Rust et Cargo dans devenv. Limiter le changement à la configuration, au câblage et à Publisher. Résoudre une copie de Publisher par ticket pour toutes les opérations. Enregistrer atomiquement les identités hors des copies. Conserver le suivi interne ReviewTarget et la politique review.
Constitution I–V vérifiée avant et après conception. Aucun ajout de dépendance. Doubles GitHub, Git local et tests de refus.

## Intégration
1. Le workflow fournit les préfixes ou noms exacts et les cibles. Le service importe ces références dans une nouvelle copie. La consigne de fusion appartient au prompt.
2. L’adaptateur GitHub contrôle les paramètres et le dépôt, réserve la branche et confirme la PR. Pour une déclaration, il lit directement le numéro fourni et vérifie le bloc de liaison avant tout enregistrement.
3. Les lectures de revue rechargent le registre. La recherche historique permet de retrouver une PR antérieure à la migration.

## Validation
Les tests de src/adapters/github/publish/tests.rs utilisent un dépôt Git local et un double GitHub. Les tests d’orchestration vérifient que le prompt transmet la référence du conflit sans imposer de stratégie.
