# Recherche et décisions

| Décision | Motivation | Alternatives examinées |
| --- | --- | --- |
| Une crate Rust, Linux, devenv avec nixpkgs verrouillé, Git et Bash disponibles dans le shell | Une chaîne déclarative suffit pour le binaire et les tests. L’édition 2024 requiert Rust 1.85 ou plus. | Workspace Cargo et rust-overlay, utiles si des composants ou une version de compilateur doivent évoluer séparément. |
| Tokio et état en mémoire | Horloge contrôlable en test, échéances indépendantes, lecture des sorties de l’agent et arrêt pendant une tentative. | Threads et horloges gérés manuellement. Base persistante, hors besoin pour la reprise du MVP. |
| GitHub Issues en lecture seule | Le projet est déjà hébergé sur GitHub. Une étiquette explicite limite les tickets routables et un jeton de lecture suffit. | Linear demanderait un second service. Un gestionnaire local reste utile pour les tests. |
| Codex app-server via stdio | Symphony documente ce profil et le client peut suivre les tours et arrêter les sessions. La recette cible Codex CLI 0.174.0. Les fixtures seront dérivées du schéma de cet exécutable. | Exécution ponctuelle via une CLI de haut niveau, qui ne couvre pas le contrat de session Symphony. |
| Clone Git indépendant depuis une source locale approuvée | Prépare automatiquement une copie de travail sans les changements non commités. Un clone sans partage d’objets et une publication par renommage permettent de distinguer une copie prête d’une préparation échouée. | Worktree, qui partage les métadonnées et objets du dépôt source. Copie brute, qui exige une politique sur les fichiers locaux et l’historique Git. |
| Serde et yaml_serde pour la configuration, liquid pour le prompt | Réutilise des parseurs existants et conserve la syntaxe du workflow. Des fixtures vérifieront l’échec sur variable ou filtre inconnu. | Parseurs maison et substitution de chaînes, qui ne couvrent pas les diagnostics ou la syntaxe attendue. |
| reqwest avec Rustls, serde_json et time à la frontière des intégrations | HTTP typé, négociation TLS, décodage du protocole et comparaison correcte des dates indépendamment de leur fuseau. | CLI GitHub comme transport et tri textuel des dates, qui compliquent la classification des erreurs ou peuvent fausser l’ordre. |
| sha2 et tracing | Suffixes déterministes résistants aux collisions, événements structurés filtrables. | Hachage interne non stable et journaux texte libres. |

Références — [Rust dans devenv](https://devenv.sh/languages/rust/),
[Git clone](https://git-scm.com/docs/git-clone),
[tests Tokio](https://tokio.rs/tokio/topics/testing),
[yaml_serde](https://docs.rs/crate/yaml_serde/latest),
[Liquid](https://docs.rs/liquid/),
[GitHub Issues](https://docs.github.com/en/rest/issues/issues),
[pagination GitHub](https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api),
[limites GitHub](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api),
[Codex app-server](https://developers.openai.com/codex/app-server/).

## Choix opérationnels

Le dépôt source et le workflow sont contrôlés par l’opérateur. Le code est préparé depuis un commit
local et l’identité de ce commit est journalisée. Le service crée le clone dans un emplacement
temporaire privé sous la racine, puis publie le répertoire prêt par renommage sur le même système de
fichiers. Une copie existante validée est ouverte telle quelle, sans remise à zéro. Un échec nettoie
uniquement la préparation appartenant à la tentative.

L’agent dispose d’une configuration dédiée, de permissions d’écriture limitées à l’espace du ticket
et d’un accès réseau désactivé pour ses commandes. Les demandes d’approbation interactives sont
refusées. Le processus reçoit uniquement les variables nécessaires à son exécution et à sa propre
authentification. Aucun accès en écriture au gestionnaire de tickets n’est configuré.
