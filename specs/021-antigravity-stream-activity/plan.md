# Plan — Activité Antigravity en direct

**Ticket** GH-49 | **Spécification** [spec.md](spec.md)

## Résumé

Traduire les trames headless d’Antigravity dans l’adaptateur Rust existant.
Les réponses en cours alimentent le compte rendu du ticket. Les réponses closes,
outils et délégations produisent des étapes normalisées.

## Contexte technique

Rust édition 2024, Tokio, serde_json et Cargo, sans nouvelle dépendance.
Les trames restent internes à `src/adapters/antigravity.rs`. Le tableau de bord
reçoit les événements existants et conserve ses limites de 50 étapes, 200
caractères par étape et 2 000 caractères par compte rendu. L’agrégation native
utilise au plus 50 réponses simultanées et 16 Kio de texte brut par réponse.

## Contrôle constitutionnel

| Principe | Justification |
| --- | --- |
| I. Symphony | Les §§ 13.1, 13.4, 13.7 et 17.6 de `SPEC.md` encadrent la projection d’activité et les tests. Les décisions de granularité et de confidentialité sont décrites dans le contrat. |
| II. Rust | La traduction et les tests de contrat restent en Rust et passent par Cargo. |
| III. devenv | L’environnement versionné existant fournit Rust, Node.js, Git et Bash. |
| IV. Intégrations | Le schéma natif reste dans l’adaptateur. Les événements internes assurent la propagation vers le tableau de bord. |
| V. Validation | Des jeux de trames couvrent la progression, les bornes, les formats historiques, les outils, la confidentialité et la réflexion. |

La conception conserve la séparation entre suivi du tour et affichage, y compris
les signaux existants de vie et le calcul des métriques.

## Structure et phases

- Préparation de la traduction à partir du [protocole natif](research.md).
- Conception de l’[état transitoire](data-model.md) et du [contrat](contracts/activity.md).
- Ajout des scénarios dans `tests/fixtures/fake_antigravity.sh` et
  `tests/antigravity_contract.rs` puis implémentation dans `src/adapters/antigravity.rs`.
- Description de la granularité native dans `README.md` et mise à jour du
  champ `last_turn_summary` dans le contrat du tableau de bord de GH-40.
- Relecture et vérification via le [guide](quickstart.md).
