# Plan — Configurer codex.model dans WORKFLOW.md

**Ticket** GH-80
**Date** 2026-12-13
**Spécification** [spec.md](spec.md)

## Résumé

Ajouter une sélection de modèle optionnelle à `CodexSettings`. Le chargeur la valide lors du chargement initial et du rechargement. L’adaptateur transmet le choix à l’ouverture du fil. Le service réutilise sa configuration et son cycle de rechargement existants.

## Contexte technique

Rust (édition 2024), Cargo et devenv. Réutiliser serde, serde_json et le chargement du front matter YAML. Codex communique par JSON-RPC sur les flux standard. Les tests de la fonctionnalité utilisent le faux app-server et le suivi de tickets en mémoire. Aucun composant ni dépendance supplémentaire.

## Constitution

- **I — Symphony**. Le modèle est un réglage du profil Meloetta. Le cycle de validation et de rechargement applique §6.2–6.3. Les choix propres au profil sont consignés dans [research.md](research.md).
- **II–III — Rust et devenv**. Code et tests en Rust. Utiliser Cargo dans devenv quand l’environnement est disponible.
- **IV — Intégrations isolées**. Le chargeur traite le type et la forme du champ. L’adaptateur Codex possède la sérialisation JSON-RPC. Les tests utilisent des doubles locaux.
- **V — Validation automatisée**. Couvrir parsing, défaut, erreurs, rechargement et requêtes du faux app-server. Exécuter la sélection Cargo sans socket prescrite pour le ticket.

La conception conserve ces cinq principes et utilise le chemin normal de chargement, de planification et de lancement.

## Structure et phases

1. Confirmer le contrat app-server et le comportement de rechargement dans [research.md](research.md).
2. Décrire le [modèle de données](data-model.md), le [contrat YAML et JSON-RPC](contracts/codex-model.md) et la [validation](quickstart.md).
3. Dans `tests/workflow.rs` et `tests/codex_contract.rs`, couvrir d’abord les nouveaux comportements. Réutiliser le mode `record` de `tests/fixtures/fake_app_server.sh`.
4. Dans `src/workflow.rs`, réutiliser le désérialiseur de chaîne optionnelle stricte et vérifier la chaîne au chargement, quel que soit l’agent sélectionné. Dans `src/adapters/codex.rs`, insérer `model` dans les paramètres de `thread/start` seulement si renseigné. Le chemin existant clone les réglages pour chaque tentative.
5. Présenter l’option dans `WORKFLOW.md` et `README.md`. Relire le diff et exécuter la validation prescrite.
