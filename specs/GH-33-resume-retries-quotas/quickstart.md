# Vérifier la reprise

Depuis la racine du dépôt, exécuter `devenv shell cargo test --locked --test orchestration restart_`, puis `devenv shell cargo test --locked`.

Les fixtures utilisent un tracker local, de vraies copies Git et un agent contrôlé par le test. La suite ciblée vérifie les échéances futures et échues, l’indisponibilité pour quota au premier cycle, l’évolution des tickets et de leur périmètre, la lecture partielle de l’état, la copie d’une tentative interrompue et le suivi de la même publication. L’état est régénéré lors des transitions observées par les tests. Voir le [contrat d’exploitation](contracts/recovery.md) pour son emplacement et ses garanties.
