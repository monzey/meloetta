# Spécification — Pipeline de tests et de vérification

**Ticket** : GH-122
**Créée le** : 2026-12-23
**Statut** : Brouillon

**Entrée** : Compléter et fiabiliser le pipeline de tests et de vérification CI/CD. La suite fonctionnelle existante reste la référence. Le pipeline doit refuser un écart de forme, un avertissement statique, une erreur de lint du tableau de bord ou une vulnérabilité de dépendance non justifiée. La publication et le paquet Nix doivent exercer le tableau de bord avant les tests Rust qui embarquent ses fichiers. Un parcours navigateur minimal doit exercer le binaire réel. La section de vérifications du workflow doit citer exactement les cibles de tests et leurs contraintes de socket.

Hors orchestration. Aucune exigence Symphony n’est modifiée. Le principe V de la constitution couvre les contrôles ajoutés.

## Scénarios et tests

### US1 — Refuser une modification non conforme (P1)

Une personne qui maintient Meloetta ouvre une proposition. Le pipeline de vérification refuse la proposition si le code Rust n’est pas formaté, si l’analyse statique Rust signale un avertissement, si le lint du tableau de bord échoue, ou si une dépendance Rust ou Node présente une vulnérabilité sans justification.

**Test indépendant** : lire le workflow de vérification et confirmer que chacun de ces contrôles est exécuté et fait échouer le job. Les écarts de formatage et les avertissements déjà présents sont corrigés, donc un dépôt propre passe.

1. **Étant donné** un écart de formatage Rust, **quand** le pipeline de vérification s’exécute, **alors** il échoue.
2. **Étant donné** un avertissement de l’analyse statique Rust sur l’ensemble des cibles, **quand** le pipeline s’exécute, **alors** il échoue.
3. **Étant donné** une erreur de lint sur les sources du tableau de bord, **quand** le pipeline s’exécute, **alors** il échoue.
4. **Étant donné** une vulnérabilité de dépendance Rust ou Node sans justification explicite, **quand** le pipeline s’exécute, **alors** il échoue. Une vulnérabilité accompagnée d’une justification écrite est acceptée.

### US2 — Vérifier le tableau de bord réellement embarqué (P1)

Lors d’une publication et lors de la construction du paquet, les tests du tableau de bord et sa compilation précèdent les tests Rust. Le test qui sert la page d’accueil vérifie les fichiers embarqués. Il ne considère plus une absence de fichiers comme un succès.

**Test indépendant** : le contrat de publication montre que l’installation, les tests et la compilation du tableau de bord précèdent les tests Rust. Après compilation du tableau de bord, le test de la page sert le HTML et les ressources associées.

1. **Étant donné** une publication, **quand** les tests Rust démarrent, **alors** le tableau de bord a déjà été installé, testé et compilé.
2. **Étant donné** des fichiers de tableau de bord embarqués, **quand** le test de la page s’exécute, **alors** il vérifie le document et ses ressources. **Étant donné** l’absence de ces fichiers, **alors** le test échoue.

### US3 — Exercer les deux suites dans Nix (P2)

`nix build` et `nix flake check` exécutent les tests Rust et les tests du tableau de bord.

**Test indépendant** : la définition du paquet lance les tests du tableau de bord pendant sa phase de vérification, et le flake expose des `checks` qui construisent ce paquet.

1. **Étant donné** le paquet Nix, **quand** sa vérification s’exécute, **alors** les tests du tableau de bord s’ajoutent aux tests Rust.
2. **Étant donné** le flake, **quand** `nix flake check` s’exécute, **alors** il construit un check qui exécute ces deux suites.

### US4 — Parcourir le tableau de bord servi par le binaire (P2)

Une personne ouvre dans un navigateur le tableau de bord servi par le binaire Meloetta. L’application SolidJS devient interactive, un événement SSE met à jour l’affichage, et une action réelle ouvre le détail d’un ticket puis demande sa relance.

**Test indépendant** : un smoke test navigateur démarre le binaire, attend l’état « En direct », ouvre le détail d’un ticket restauré et actionne la relance.

1. **Étant donné** le binaire avec le tableau de bord embarqué, **quand** le navigateur charge la page, **alors** le titre du tableau de bord est rendu par l’application et le statut passe à « En direct » après un événement SSE.
2. **Étant donné** un ticket présent dans l’état servi, **quand** l’opérateur ouvre son détail puis demande une relance, **alors** le détail affiche le ticket et l’interface confirme la demande de relance.

### US5 — Documenter les cibles sans socket (P2)

La section `## Vérifications` de `WORKFLOW.md` cite exactement les cibles Cargo locales qui ne lient pas de socket, et elle nomme les cibles qui en ouvrent.

**Test indépendant** : comparer la commande documentée à la liste des cibles d’intégration du dépôt.

1. **Étant donné** les cibles d’intégration actuelles, **quand** on lit la section, **alors** la commande locale inclut `build_version`, `claude_contract`, `cli`, `multi_workflow`, `ntfy_contract` et `release_contract` en plus des cibles déjà citées, ainsi que toute nouvelle cible du ticket qui ne lie pas de socket.
2. **Étant donné** `github_contract` et `ntfy_http_contract`, **quand** on lit la section, **alors** elle indique qu’elles ouvrent des sockets locaux et qu’elles restent dans le job `test` du workflow de vérification. Les tests `TcpListener` du suivi de projet sont ceux de `tests/github_contract/project.rs`, compilés avec `github_contract`. Les tests `--lib` de `src/adapters/github/project.rs` n’ouvrent pas de socket.

### Cas limites

- Une vulnérabilité justifiée par un identifiant et un motif non vide ne fait pas échouer l’audit. Une entrée sans motif échoue.
- Une publication dont le tableau de bord n’est pas compilé avant les tests Rust fait échouer le test d’embarquement.
- Le smoke navigateur n’utilise pas de jeton réel : le suivi distant échoue, le ticket restauré reste affiché, et la relance est confirmée par l’interface sans exiger la fin d’une tentative d’agent.
- Les contrôles locaux continuent d’exclure `github_contract`, `ntfy_http_contract` et `nix build` lorsque les tests du paquet sont activés.

## Exigences

### Exigences fonctionnelles

- **FR-001** : Le workflow de vérification doit exécuter `cargo fmt --check` et `cargo clippy --all-targets --locked -- -D warnings`, et échouer sur un écart ou un avertissement.
- **FR-002** : Les écarts de formatage déjà présents, notamment dans `src/adapters/codex.rs`, et les avertissements `clippy::cloned_ref_to_slice_refs` de `src/adapters/github/publish/tests.rs` doivent être corrigés.
- **FR-003** : Un linter JavaScript doit couvrir `dashboard/src/` et s’exécuter dans le workflow de vérification.
- **FR-004** : Le workflow de publication doit exécuter `npm --prefix dashboard ci`, `npm --prefix dashboard test` et `npm --prefix dashboard run build` avant `cargo +stable test --locked`.
- **FR-005** : `built_dashboard_and_assets_are_served_on_the_api_origin` doit vérifier les fichiers servis et échouer s’ils sont absents.
- **FR-006** : `package.nix` doit lancer `npm --prefix dashboard test` pendant la vérification du paquet. `flake.nix` doit exposer un output `checks` utilisable par `nix flake check`, et ces deux commandes doivent exécuter les tests Rust et les tests du tableau de bord.
- **FR-007** : Le workflow de vérification doit auditer les dépendances Rust (`cargo audit` ou `cargo deny`) et Node (`npm audit --prefix dashboard`), et échouer sur une vulnérabilité non justifiée.
- **FR-008** : Un smoke test navigateur doit charger le tableau de bord servi par le binaire `meloetta`, constater l’interactivité SolidJS, une mise à jour SSE, l’ouverture du détail d’un ticket et une demande de relance.
- **FR-009** : La section `## Vérifications` de `WORKFLOW.md` doit correspondre exactement aux cibles de tests actuelles et à leurs contraintes de socket, selon US5.

### Entités

- **Contrôle de pipeline** : une étape qui échoue le workflow lorsqu’une règle de forme, d’analyse, de lint ou d’audit n’est pas satisfaite.
- **Justification d’audit** : un identifiant de vulnérabilité associé à un motif non vide, qui autorise cette seule vulnérabilité.
- **Cible de test** : une cible Cargo ou une suite du tableau de bord, avec ou sans ouverture de socket local.
- **Parcours navigateur** : une session du binaire réel et un navigateur qui charge la page, reçoit un événement SSE et agit sur un ticket.

## Critères de réussite

- **SC-001** : Sur une modification non conforme, le pipeline de vérification échoue pour chacune des quatre familles de US1. Sur un dépôt conforme, ces contrôles passent.
- **SC-002** : Une publication et le paquet Nix n’exécutent les tests Rust qu’après les tests et la compilation du tableau de bord, et le test de la page vérifie au moins un script et une feuille de style servis.
- **SC-003** : `nix build` et `nix flake check` exécutent les deux suites. Le smoke navigateur observe « En direct », le détail du ticket et la confirmation de relance.
- **SC-004** : La section `## Vérifications` cite chaque cible sans socket dans sa commande et chaque cible avec socket dans ses exclusions, sans cible manquante ni cible en trop.

## Hypothèses

- Le job `test` existant continue d’exécuter la suite Cargo complète, y compris les cibles qui ouvrent un socket. Les nouveaux contrôles statiques et le smoke navigateur peuvent occuper des jobs du même workflow.
- Biome est le linter JavaScript. `cargo deny` est l’audit Rust, limité aux avis de sécurité. Une exception n’est valide qu’avec un motif non vide.
- Le tableau de bord de production est une application client. « Hydratation » désigne le rendu interactif SolidJS dans le navigateur, observé par le titre rendu et par une action DOM, pas un HTML pré-rendu.
- Le smoke restaure un ticket via le fichier de reprise du binaire. Le suivi GitHub distant peut échouer. La relance est jugée sur le message d’interface, puis le processus est arrêté.
- Les tests locaux de cette copie n’ouvrent pas de socket pour prouver la restriction. `nix build` n’est pas lancé ici tant que la vérification du paquet exécute `github_contract`.
