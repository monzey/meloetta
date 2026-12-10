# Validation — GH-28

Depuis la racine du dépôt, exécuter `devenv shell -- cargo test --locked`. Les contrôles ciblés sont `cargo test --locked --test workflow`, `cargo test --locked --test orchestration`, `cargo test --locked --test codex_contract`, `cargo test --locked --test antigravity_contract` et les tests de publication. Lancer aussi `npm --prefix dashboard test` et `npm --prefix dashboard run build` après installation des dépendances du tableau de bord.

1. Vérifier les préférences et la compatibilité des fichiers à un seul agent.
2. Provoquer un quota explicite avec un faux exécutable. Observer le second agent dans la copie existante. Comparer avec un refus, un problème d’authentification et une indisponibilité ordinaire.
3. Faire signaler un quota aux deux agents et vérifier l’attente jusqu’à la première échéance. Contrôler le motif, l’agent et la date dans le tableau de bord.
4. Reprendre une PR brouillon existante depuis l’autre agent. Vérifier l’unicité de la PR et l’exigence de réussite de la CI pour le SHA publié.
