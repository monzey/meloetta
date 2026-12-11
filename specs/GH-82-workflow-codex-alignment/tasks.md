# Tâches — Alignement de WORKFLOW.md et CodexSettings sur Symphony §5.3 et §5.3.6 (GH-82)

**Entrée** : Documents de conception dans `specs/GH-82-workflow-codex-alignment/` (`spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/workflow-codex.md`, `quickstart.md`).

**Tests** : Exigés par la constitution (principe V) et par les critères d’acceptation du ticket (`tests/workflow.rs` et `tests/codex_contract.rs`). Commande Cargo locale obligatoire (sans socket `github_contract`) :

```sh
cargo test --locked --lib --bins \
  --test antigravity_contract --test codex_contract --test grok_contract \
  --test orchestration --test speckit --test workflow --test workspace
```

## Phase 1 : Préparation

**Objectif** : Vérifier le socle existant et préparer les supports de test sans casser les contrats existants.

- [X] T001 Ajouter un mode `record` (enregistrement JSON de `thread/start` et `turn/start` dans `$log_dir/fixture-thread-requests` et `$log_dir/fixture-turn-requests` sans contraindre `"sandbox":"workspace-write"`) tout en préservant les modes existants dans `tests/fixtures/fake_app_server.sh`

## Phase 2 : Socle de configuration

**Objectif** : Aucune dépendance externe ni infrastructure partagée supplémentaire à initialiser ; les modifications de `src/workflow.rs` sont directement structurées par user story ci-dessous.

## Phase 3 : US1 — Compatibilité ascendante du chargement de `WORKFLOW.md` (P1) 🎯 MVP

**Objectif** : Ignorer les clés top-level inconnues (`SPEC.md` §5.3) et préserver les clés inconnues de `tracker.provider` (`SPEC.md` §5.3.1) tout en conservant le rejet strict sur les sections Meloetta connues et sur `tracker.provider.{repository,token}`.

**Test indépendant** : `cargo test --locked --test workflow` valide l’acceptation des extensions top-level inconnues (dont `worker`), la préservation des clés additionnelles de `tracker.provider`, et le rejet strict des clés/valeurs invalides dans les sections connues et sur `repository`/`token`.

### Implémentation US1

- [X] T002 [US1] Retirer `#[serde(deny_unknown_fields)]` de `Settings` dans `src/workflow.rs` afin d’ignorer les clés top-level inconnues tout en maintenant l’exigence d’un front matter objet délimité par `---` et en conservant `#[serde(deny_unknown_fields)]` sur chaque sous-section connue
- [X] T003 [US1] Retirer `#[serde(deny_unknown_fields)]` de `Provider`, ajouter `#[serde(flatten)] pub extra: BTreeMap<String, serde_json::Value>` et dériver `Clone, Debug, Deserialize, PartialEq` dans `src/workflow.rs` tout en préservant la validation stricte de `repository` (`owner/repo`) et `token` (`$ENV_VAR`)

### Tests US1

- [X] T004 [US1] Mettre à jour et compléter `tests/workflow.rs` pour vérifier l’acceptation des clés top-level inconnues (`worker`, extensions scalaires/listes/objets), la préservation des clés supplémentaires variées dans `tracker.provider.extra`, le rejet de `repository`/`token` invalides même avec clés supplémentaires, et le rejet persistant des clés inconnues dans les sections connues (`tracker`, `workspace`, `codex`, `hooks`, `agent`, `github_publish`, `server`)

**Point de contrôle US1** : `cargo test --locked --test workflow` passe pour la tolérance aux clés inconnues et la validation stricte des sections connues.

## Phase 4 : US2 — Politiques Codex pass-through et préservation des défauts durcis (P1)

**Objectif** : Exposer `codex.approval_policy`, `codex.thread_sandbox` et `codex.turn_sandbox_policy` dans `CodexSettings`, valider leur forme de base, préserver strictement les défauts durcis lorsqu’ils sont omis (y compris `<cwd>/.git` avec `github_publish`) et transmettre les surcharges dans `thread/start` et `turn/start`.

**Test indépendant** : `cargo test --locked --test workflow --test codex_contract` vérifie le parsing/validation des formes valides et invalides ainsi que les charges JSON exactes envoyées dans `thread/start` et `turn/start` par défaut (avec et sans `github_publish`) et avec surcharges (y compris sur les tours de continuation).

### Implémentation US2

- [X] T005 [US2] Étendre `CodexSettings` dans `src/workflow.rs` avec `pub approval_policy: Option<serde_json::Value>`, `pub thread_sandbox: Option<String>`, `pub turn_sandbox_policy: Option<serde_json::Value>` (tous `None` par défaut, avec dérives `Clone, Debug, Deserialize, PartialEq`) et valider leurs formes de base dès qu’ils sont `Some` : `approval_policy` chaîne non vide sans caractère de contrôle ou objet non vide (avec `granular` objet non vide s’il est présent) ; `thread_sandbox` chaîne non vide sans caractère de contrôle ; `turn_sandbox_policy` objet contenant `"type"` chaîne non vide sans caractère de contrôle (et si `"writableRoots"` est présent, tableau de chaînes non vides sans caractère de contrôle)
- [X] T006 [US2] Mettre à jour `Session::execute` dans `src/adapters/codex.rs` pour transmettre `approval_policy` (défaut `"never"`) dans `thread/start` et `turn/start`, `thread_sandbox` (défaut `"workspace-write"`) dans `thread/start`, et `turn_sandbox_policy` (défaut `{"type": "workspaceWrite", "writableRoots": [<cwd> (, <cwd>/.git si publisher actif)], "networkAccess": false, "excludeSlashTmp": true, "excludeTmpdirEnvVar": true}`) dans `turn/start` tout en préservant le refus headless `decline` sur les requêtes d’approbation

### Tests US2

- [X] T007 [P] [US2] Ajouter dans `tests/workflow.rs` les tests de `CodexSettings` couvrant les défauts (`None` par omission ou `null`), les surcharges valides (chaînes, objet `approval_policy.granular`, politiques `turn_sandbox_policy` `readOnly`/`workspaceWrite`/`dangerFullAccess`/`externalSandbox`), et le rejet explicite de chaque forme invalide (y compris lorsque `codex` n’est pas l’agent principal)
- [X] T008 [P] [US2] Ajouter dans `tests/codex_contract.rs` les tests vérifiant les payloads JSON exacts de `thread/start` et `turn/start` pour : (a) les défauts durcis sans `github_publish`, (b) la politique par défaut avec `github_publish` incluant `<cwd>/.git` dans `writableRoots` (et vérifié aussi par `src/adapters/github/publish/tests.rs`), (c) des surcharges partielles et complètes (y compris `approval_policy` objet `granular`, `thread_sandbox`, `turn_sandbox_policy` sur plusieurs tours)

**Point de contrôle US2** : `cargo test --locked --test workflow --test codex_contract` et les tests unitaires `src/adapters/github/publish/tests.rs` passent.

## Phase 5 : US3 — Application à chaud et résilience au rechargement (P1)

**Objectif** : Garantir que les modifications valides de `codex.approval_policy`, `codex.thread_sandbox` et `codex.turn_sandbox_policy` (ainsi que le retour aux défauts et l’ajout de clés top-level inconnues) dans `WORKFLOW.md` s’appliquent à la tentative suivante sans redémarrage, et qu’un rechargement invalide conserve la dernière configuration valide.

**Test indépendant** : `cargo test --locked --test codex_contract` exécute un scénario d’orchestrateur avec `Orchestrator::from_workflow` et `Codex` rechargeant `WORKFLOW.md` entre deux tentatives (valide -> invalide -> retour aux défauts).

### Tests US3

- [X] T009 [US3] Ajouter dans `tests/codex_contract.rs` un test de rechargement à chaud de `WORKFLOW.md` via `Orchestrator::from_workflow` et `Codex` vérifiant : (1) première tentative avec défauts durcis, (2) rechargement valide avec clés top-level inconnues + `tracker.provider` étendu + surcharges `codex.{approval_policy,thread_sandbox,turn_sandbox_policy}` appliquées dès la tentative suivante, (3) rechargement invalide rejeté qui conserve la configuration précédente active, et (4) retour aux défauts par omission ou `null`

**Point de contrôle US3** : Le rechargement à chaud valide et invalide passe de manière déterministe dans `tests/codex_contract.rs`.

## Phase 6 : US4 — Documentation des options Codex et des choix du profil Meloetta (P2)

**Objectif** : Documenter clairement dans `README.md` et `SPEC.md` les champs optionnels `codex.approval_policy`, `codex.thread_sandbox`, `codex.turn_sandbox_policy`, leurs défauts sécurisés, la tolérance aux clés inconnues et les restrictions volontaires conservées pour le profil Meloetta.

**Test indépendant** : Relecture croisée de `README.md`, `SPEC.md` et `spec.md` confirmant la couverture de tous les points de FR-010 sans contradiction avec la constitution.

### Implémentation US4

- [X] T010 [P] [US4] Mettre à jour `README.md` pour documenter la section `codex` (`command`, `approval_policy`, `thread_sandbox`, `turn_sandbox_policy`, délais, défauts durcis, interaction avec `github_publish`, refus headless des approbations interactives, rechargement à chaud), la tolérance aux clés top-level inconnues et `tracker.provider`, ainsi que les choix volontaires du profil Meloetta (`---` requis, `workspace.root` requis, `workspace.source` requis, `tracker.required_labels` non vide selon §15.5)
- [X] T011 [P] [US4] Mettre à jour `SPEC.md` (§5.2, §5.3, §5.3.1, §5.3.3, §5.3.6, §15.5 et §17.1 selon pertinence) pour documenter explicitement les défauts durcis Codex de Meloetta, la tolérance/préservation des clés inconnues et les choix d’implémentation et durcissements conservés pour le profil Meloetta

**Point de contrôle US4** : `README.md` et `SPEC.md` sont alignés avec l’implémentation et la constitution.

## Phase 7 : Vérification finale et contrôle qualité

**Objectif** : Valider l’ensemble de la suite locale sans socket, vérifier l’absence d’avertissement ou d’écart hors périmètre, et relire le diff final.

- [X] T012 Exécuter la suite Cargo locale obligatoire sans socket (`cargo test --locked --lib --bins --test antigravity_contract --test codex_contract --test grok_contract --test orchestration --test speckit --test workflow --test workspace`) et vérifier que tous les tests passent sans erreur ni régression
- [X] T013 Relire `git diff` et `git status` par rapport aux critères d’acceptation du ticket GH-82, à `spec.md`, `plan.md` et `tasks.md` avant la publication

## Dépendances et ordre d’exécution

- **Phase 1 (T001)** -> débloque les tests contractuels Codex (T008, T009).
- **Phase 3 (US1 : T002 -> T003 -> T004)** -> indépendante et livrable comme premier incrément MVP.
- **Phase 4 (US2 : T005 -> T006 -> T007, T008)** -> T005 modifie `src/workflow.rs` après T002–T003 ; T007 et T008 sont parallélisables une fois T005 et T006 terminés.
- **Phase 5 (US3 : T009)** -> dépend de T001, T005 et T006.
- **Phase 6 (US4 : T010, T011)** -> parallélisables entre elles, peuvent être réalisées après ou en parallèle de l’implémentation et finalisées avant T012–T013.
- **Phase 7 (T012 -> T013)** -> dépend de toutes les phases précédentes.

## Exemples d’exécution en parallèle

```text
# Tests US2 (fichiers distincts) :
- T007 [P] [US2] tests/workflow.rs
- T008 [P] [US2] tests/codex_contract.rs

# Documentation US4 (fichiers distincts) :
- T010 [P] [US4] README.md
- T011 [P] [US4] SPEC.md
```

## Stratégie d’implémentation

1. **MVP (US1)** : Tolérance aux clés inconnues (`Settings` + `Provider::extra`) validée par `tests/workflow.rs`.
2. **Incrément 2 (US2)** : Champs pass-through `CodexSettings` + transmission dans `src/adapters/codex.rs` + tests `tests/workflow.rs` et `tests/codex_contract.rs`.
3. **Incrément 3 (US3)** : Vérification complète du rechargement à chaud dans `tests/codex_contract.rs`.
4. **Incrément 4 (US4)** : Mise à jour documentaire dans `README.md` et `SPEC.md`, puis exécution complète des vérifications locales.
