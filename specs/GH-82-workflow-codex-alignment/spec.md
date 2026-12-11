# Spécification — Alignement de WORKFLOW.md et CodexSettings sur Symphony §5.3 et §5.3.6 (GH-82)

**Branche de publication** `meloetta/GH-82`

**Créée le** 2026-12-11

**Statut** Prête pour la planification

**Entrée** GH-82 — Aligner WORKFLOW.md et CodexSettings sur Symphony §5.3 et §5.3.6

**Exigences Symphony couvertes** : `SPEC.md` §5.2, §5.3, §5.3.1, §5.3.3, §5.3.6, §6.2, §6.3, §6.4, §10.5, §15.5, §17.1 et §17.5.

## Scénarios et tests

### US1 — Compatibilité ascendante du chargement de `WORKFLOW.md` (P1)

Un opérateur utilise un fichier `WORKFLOW.md` conforme à Symphony qui comporte des sections d’extension supplémentaires (par exemple `worker` ou une future extension) ou des clés additionnelles dans `tracker.provider`. Il veut que Meloetta charge ce workflow sans erreur tout en continuant de rejeter toute configuration invalide ou faute de frappe dans les sections gérées par Meloetta.

**Priorité** : C’est la conformité fondamentale au schéma extensible Symphony (§5.3 et §5.3.1) : sans tolérance aux clés inconnues, un workflow Symphony valide est rejeté dès le démarrage ou au rechargement à chaud.

**Test indépendant** : Charger un `WORKFLOW.md` contenant des clés inconnues de premier niveau (scalaire, liste ou objet, dont `worker`) ainsi que des clés supplémentaires dans `tracker.provider`, vérifier que le chargement réussit et que les clés supplémentaires de `tracker.provider` sont préservées ; vérifier en parallèle que les champs GitHub requis (`repository`, `token`) et les clés inconnues ou mal typées dans les sections gérées par Meloetta restent rejetés.

**Scénarios d’acceptation** :

1. **Étant donné** un `WORKFLOW.md` valide comportant une ou plusieurs clés inconnues de premier niveau (par exemple `worker` ou une extension future), **quand** le workflow est chargé ou rechargé, **alors** ces clés inconnues sont ignorées et le chargement réussit.
2. **Étant donné** un `WORKFLOW.md` comportant des clés supplémentaires dans `tracker.provider` en plus de `repository` et `token`, **quand** le workflow est chargé, **alors** le chargement réussit et les clés supplémentaires de `tracker.provider` sont préservées par la couche de configuration cœur.
3. **Étant donné** un `WORKFLOW.md` dont `tracker.provider` omet ou invalide `repository` ou `token`, **quand** le workflow est chargé, **alors** la validation échoue explicitement, même si d’autres clés supplémentaires sont présentes.
4. **Étant donné** un `WORKFLOW.md` comportant une clé inconnue ou une valeur de type invalide à l’intérieur d’une section gérée par Meloetta (`tracker`, `workspace`, `hooks`, `polling`, `agent`, `codex`, `antigravity`, `grok`, `github_publish`, `server`) ou un en-tête YAML qui n’est pas un objet, **quand** le workflow est chargé, **alors** la configuration est rejetée avec une erreur explicite.

---

### US2 — Configuration optionnelle pass-through des politiques Codex et préservation des défauts durcis (P1)

Un opérateur souhaite personnaliser finement les politiques d’approbation et de bac à sable transmises à `codex app-server` (`codex.approval_policy`, `codex.thread_sandbox` et `codex.turn_sandbox_policy`) depuis `WORKFLOW.md`, tout en conservant automatiquement la posture durcie actuelle de Meloetta lorsque ces champs ne sont pas renseignés.

**Priorité** : Permet d’aligner la configuration Codex sur `SPEC.md` §5.3.6 et §6.4 sans régression de sécurité sur les déploiements existants.

**Test indépendant** : Lancer une session Codex sans ces trois champs (avec et sans publication GitHub) et vérifier que les requêtes de démarrage de thread et de tour transmettent exactement les valeurs durcies historiques (`never`, `workspace-write`, `workspaceWrite` sans réseau avec `<cwd>` et `<cwd>/.git` si publication active) ; puis lancer une session avec des surcharges valides (chaînes et objets structurés) et vérifier leur transmission exacte ainsi que le rejet des formes invalides.

**Scénarios d’acceptation** :

1. **Étant donné** un `WORKFLOW.md` qui omet `codex.approval_policy`, `codex.thread_sandbox` et `codex.turn_sandbox_policy` (ou les renseigne à `null`), **quand** une session Codex démarre sans publication GitHub, **alors** le démarrage de thread envoie `approvalPolicy: "never"` et `sandbox: "workspace-write"`, et chaque démarrage de tour envoie `approvalPolicy: "never"` et une politique `sandboxPolicy` `workspaceWrite` limitée au répertoire de travail avec `networkAccess: false`, `excludeSlashTmp: true` et `excludeTmpdirEnvVar: true`.
2. **Étant donné** un `WORKFLOW.md` sans `codex.turn_sandbox_policy` avec `github_publish` activé, **quand** une session Codex démarre un tour, **alors** la politique par défaut `workspaceWrite` inclut à la fois `<cwd>` et `<cwd>/.git` dans `writableRoots`.
3. **Étant donné** un `WORKFLOW.md` renseignant `codex.approval_policy` (chaîne non vide telle que `"on-request"` ou objet non vide tel que `{"granular": {...}}`), `codex.thread_sandbox` (chaîne non vide telle que `"read-only"` ou `"danger-full-access"`) et/ou `codex.turn_sandbox_policy` (objet portant un champ `"type"` chaîne non vide, par exemple `{"type": "readOnly", "networkAccess": false}` ou `{"type": "workspaceWrite", ...}`), **quand** la session Codex démarre, **alors** les valeurs configurées sont transmises telles quelles au démarrage de thread (`approvalPolicy`, `sandbox`) et au démarrage de tour (`approvalPolicy`, `sandboxPolicy`).
4. **Étant donné** un `WORKFLOW.md` renseignant une valeur de forme invalide pour `codex.approval_policy` (chaîne vide/blanche, nombre, booléen, liste, objet vide ou bloc `granular` non objet/vide), `codex.thread_sandbox` (chaîne vide/blanche ou valeur non textuelle) ou `codex.turn_sandbox_policy` (valeur non objet, objet vide, champ `type` absent/vide/non textuel, ou `writableRoots` non liste de chaînes non vides), **quand** le workflow est chargé ou rechargé, **alors** la configuration est rejetée avec un message explicite.

---

### US3 — Application à chaud des réglages Codex et résilience au rechargement invalide (P1)

Un opérateur ajuste `codex.approval_policy`, `codex.thread_sandbox` ou `codex.turn_sandbox_policy` (ou ajoute une extension top-level) dans `WORKFLOW.md` pendant que Meloetta tourne. Il veut que les prochaines tentatives utilisent immédiatement les nouveaux réglages sans redémarrage, et qu’une erreur de saisie dans `WORKFLOW.md` laisse la dernière configuration valide active.

**Priorité** : Exigence normative de `SPEC.md` §6.2–6.3 pour garantir l’exploitation continue sans redémarrage.

**Test indépendant** : Démarrer l’orchestrateur avec un `WORKFLOW.md` par défaut, modifier le fichier pour définir de nouvelles politiques Codex et une clé top-level inconnue, vérifier que la tentative suivante reçoit les nouvelles valeurs ; introduire ensuite une valeur Codex invalide et vérifier que le service reste actif en conservant la dernière configuration valide.

**Scénarios d’acceptation** :

1. **Étant donné** un service actif ayant exécuté une tentative avec les défauts Codex, **quand** `WORKFLOW.md` est modifié à chaud avec des valeurs valides pour `codex.approval_policy`, `codex.thread_sandbox` et `codex.turn_sandbox_policy`, **alors** la tentative suivante démarre son thread et ses tours avec les nouvelles valeurs sans redémarrer le service.
2. **Étant donné** un service actif avec une configuration valide, **quand** `WORKFLOW.md` est modifié à chaud avec une surcharge Codex de forme invalide, **alors** le rechargement échoue proprement sans arrêter le service et conserve la dernière configuration valide effective.

---

### US4 — Documentation explicite des réglages Codex et des choix du profil Meloetta (P2)

Un opérateur ou un contributeur consulte `README.md` et `SPEC.md` pour configurer Codex ou comprendre les différences volontaires entre le schéma générique Symphony et le profil durci de Meloetta. Il trouve la référence complète des champs Codex optionnels, leurs défauts sécurisés et les restrictions volontaires documentées conformément au principe I de la constitution et à `SPEC.md` §15.5.

**Priorité** : Garantit la transparence opérationnelle et la conformité documentaire exigée par la constitution.

**Test indépendant** : Relire `README.md` et `SPEC.md` et vérifier la présence de la documentation complète pour `codex.approval_policy`, `codex.thread_sandbox`, `codex.turn_sandbox_policy`, leurs défauts durcis, la posture headless sur les approbations, la tolérance aux clés inconnues ainsi que les choix volontaires du profil Meloetta (front matter requis, `workspace.root` requis sans défaut `<tmp>`, `workspace.source` requis, `tracker.required_labels` non vide en durcissement §15.5).

**Scénarios d’acceptation** :

1. **Étant donné** un opérateur consultant `README.md`, **quand** il cherche comment configurer `codex`, **alors** il trouve les champs optionnels `approval_policy`, `thread_sandbox` et `turn_sandbox_policy`, leurs défauts sécurisés, l’effet avec `github_publish`, le rechargement à chaud et les choix volontaires du profil `WORKFLOW.md` de Meloetta.
2. **Étant donné** un lecteur consultant `SPEC.md`, **quand** il vérifie la conformité du profil Meloetta aux sections §5.2, §5.3, §5.3.1, §5.3.3, §5.3.6 et §15.5, **alors** chaque choix d’implémentation et mesure de durcissement conservé par Meloetta y est explicitement documenté.

---

### Cas limites

- Une clé top-level inconnue de type complexe (objet imbriqué comme `worker: { ssh_hosts: [...] }`, liste ou valeur `null`) ne doit pas perturber le chargement ni le rechargement du workflow.
- Des clés supplémentaires dans `tracker.provider` de types variés (chaîne, booléen, entier, objet imbriqué, liste) sont conservées intactes sans casser la validation ni la comparaison d’état du fournisseur lors d’un rechargement.
- Une valeur `null` explicite pour `codex.approval_policy`, `codex.thread_sandbox` ou `codex.turn_sandbox_policy` équivaut à son omission et rétablit le défaut durci de Meloetta (utile lors d’un rechargement à chaud pour revenir au défaut).
- Une surcharge partielle (par exemple uniquement `codex.thread_sandbox` sans `codex.turn_sandbox_policy`, ou uniquement `codex.approval_policy`) n’affecte que le ou les champs renseignés ; les champs omis conservent leurs défauts durcis respectifs (y compris l’ajout de `<cwd>/.git` dans `writableRoots` si `github_publish` est actif et `codex.turn_sandbox_policy` est omis).
- Une surcharge explicite de `codex.turn_sandbox_policy` est transmise telle quelle à `turn/start`, même lorsque `github_publish` est actif (l’opérateur qui remplace la politique de tour assume la liste explicite de `writableRoots` s’il utilise `workspaceWrite`).
- Si une politique d’approbation personnalisée amène `codex app-server` à envoyer une demande d’approbation interactive en cours de session, Meloetta continue de refuser immédiatement cette demande (`decline`) sans bloquer la session (`SPEC.md` §10.5).
- Une surcharge Codex explicitement renseignée mais mal formée est rejetée au chargement même si `codex` n’est pas l’agent principal actif (évite de laisser passer une configuration cassée silencieusement).
- Les valeurs contenant des caractères de contrôle (par exemple saut de ligne ou caractère nul) dans `codex.approval_policy` (chaîne), `codex.thread_sandbox` ou `codex.turn_sandbox_policy.type` sont rejetées.
- Les restrictions volontaires du profil Meloetta (front matter `---` obligatoire, `workspace.root` obligatoire, `workspace.source` obligatoire, `tracker.required_labels` non vide) restent inchangées et clairement documentées.

## Exigences

### Exigences fonctionnelles

- **FR-001** Le chargeur de `WORKFLOW.md` DOIT ignorer les clés top-level inconnues dans le front matter YAML afin d’assurer la compatibilité ascendante avec les extensions Symphony (`SPEC.md` §5.3), tout en continuant d’exiger un front matter YAML délimité par `---` représentant un objet (`SPEC.md` §5.2).
- **FR-002** La configuration `tracker.provider` DOIT tolérer et préserver les clés inconnues côté couche de configuration cœur (`SPEC.md` §5.3.1), tout en maintenant la validation stricte des champs GitHub requis (`repository` au format `owner/repo` valide et `token` sous forme de référence `$VARIABLE`).
- **FR-003** Les sections connues configurées par Meloetta (`tracker`, `workspace`, `hooks`, `polling`, `agent`, `codex`, `antigravity`, `grok`, `github_publish`, `github_publish.review`, `github_publish.blocked`, `server`) DOIVENT continuer de rejeter explicitement les clés inconnues et les valeurs mal typées ou invalides.
- **FR-004** La configuration `codex` DOIT accepter les trois champs optionnels pass-through définis par Symphony (`SPEC.md` §5.3.6 & §6.4) : `codex.approval_policy` (valeur compatible `AskForApproval`), `codex.thread_sandbox` (valeur compatible `SandboxMode`) et `codex.turn_sandbox_policy` (valeur compatible `SandboxPolicy`). L’absence d’un champ ou la valeur `null` DOIT correspondre au défaut durci de Meloetta.
- **FR-005** La validation de `WORKFLOW.md` DOIT vérifier la forme de base de chaque champ `codex` pass-through lorsqu’il est renseigné (sans verrouiller de manière rigide une liste fermée d’énumérations futures) :
  - `codex.approval_policy` : chaîne non vide sans caractère de contrôle, ou objet non vide (et si la clé `granular` est présente, sa valeur doit être un objet non vide) ;
  - `codex.thread_sandbox` : chaîne non vide sans caractère de contrôle ;
  - `codex.turn_sandbox_policy` : objet contenant une clé `type` chaîne non vide sans caractère de contrôle (et si la clé `writableRoots` est présente, elle doit être une liste de chaînes non vides sans caractère de contrôle).
- **FR-006** Lorsque `codex.approval_policy`, `codex.thread_sandbox` ou `codex.turn_sandbox_policy` sont omis, l’adaptateur Codex DOIT conserver strictement les défauts durcis actuels de Meloetta : `approvalPolicy: "never"` dans `thread/start` et `turn/start`, `sandbox: "workspace-write"` dans `thread/start`, et `sandboxPolicy` `workspaceWrite` dans `turn/start` avec `writableRoots` contenant `<cwd>` (plus `<cwd>/.git` lorsque `github_publish` est actif), `networkAccess: false`, `excludeSlashTmp: true` et `excludeTmpdirEnvVar: true`.
- **FR-007** Lorsque `codex.approval_policy`, `codex.thread_sandbox` ou `codex.turn_sandbox_policy` sont renseignés, l’adaptateur Codex DOIT transmettre exactement la valeur configurée dans `thread/start` (`approvalPolicy`, `sandbox`) et `turn/start` (`approvalPolicy`, `sandboxPolicy`), y compris sur les tours de continuation d’une même session.
- **FR-008** Le rechargement à chaud de `WORKFLOW.md` (`SPEC.md` §6.2–6.3) DOIT appliquer les modifications valides de `codex.approval_policy`, `codex.thread_sandbox` et `codex.turn_sandbox_policy` (y compris le retour aux défauts par suppression ou mise à `null`) aux tentatives suivantes sans redémarrage, et conserver la dernière configuration valide en cas de rechargement invalide.
- **FR-009** Les suites de tests automatisés (`tests/workflow.rs` et `tests/codex_contract.rs`) DOIVENT couvrir les clés inconnues (top-level et `tracker.provider`), le rejet des clés/valeurs invalides dans les sections connues, les défauts Codex (avec et sans publication GitHub), les surcharges Codex valides et invalides, ainsi que le rechargement à chaud.
- **FR-010** `README.md` et `SPEC.md` DOIVENT documenter les nouveaux champs optionnels `codex.approval_policy`, `codex.thread_sandbox`, `codex.turn_sandbox_policy` avec leurs défauts durcis, la compatibilité ascendante sur les clés inconnues, ainsi que les choix d’implémentation et durcissements conservés pour le profil Meloetta (front matter requis, `workspace.root` requis, `workspace.source` requis, `tracker.required_labels` non vide selon §15.5).

### Entités clés

- **Configuration du workflow** : Ensemble des sections typées extraites du front matter YAML de `WORKFLOW.md`, tolérant les extensions top-level inconnues tout en validant strictement les sections connues.
- **Configuration du fournisseur de suivi (`tracker.provider`)** : Paramètres propres à l’adaptateur de suivi combinant les champs GitHub validés (`repository`, `token`) et la table des clés additionnelles préservées par la couche cœur.
- **Politiques Codex pass-through** : Ensemble des trois surcharges optionnelles (`approval_policy`, `thread_sandbox`, `turn_sandbox_policy`) résolues en valeurs de protocole effectives lors du démarrage de thread et de tour Codex, avec repli individuel sur la posture durcie par défaut de Meloetta.

## Critères de réussite

### Résultats mesurables

- **SC-001** 100 % des workflows valides contenant des extensions top-level inconnues ou des clés supplémentaires dans `tracker.provider` se chargent sans erreur et préservent les clés additionnelles de `tracker.provider`.
- **SC-002** 100 % des workflows comportant une clé inconnue ou mal typée dans une section Meloetta connue, ou une valeur de forme invalide pour `codex.approval_policy`, `codex.thread_sandbox` ou `codex.turn_sandbox_policy`, sont rejetés au chargement et au rechargement avec conservation de la dernière configuration valide.
- **SC-003** En l’absence des trois champs Codex optionnels, 100 % des paramètres envoyés à `codex app-server` (avec et sans `github_publish`) sont identiques au comportement durci historique de Meloetta.
- **SC-004** Lors d’une surcharge valide ou d’un rechargement à chaud de `WORKFLOW.md`, 100 % des nouvelles tentatives Codex reçoivent exactement les politiques configurées dès la tentative suivante sans redémarrage du service.
- **SC-005** `README.md` et `SPEC.md` couvrent l’ensemble des trois options Codex, leurs défauts sécurisés et l’ensemble des choix volontaires du profil Meloetta sans contradiction avec la constitution.

## Hypothèses

- Le champ `codex.model` est suivi séparément dans le ticket `#80` et reste hors périmètre de GH-82.
- Les restrictions volontaires actuelles de Meloetta (front matter `---` requis, `workspace.root` et `workspace.source` obligatoires, `tracker.required_labels` non vide) sont conservées comme choix d’implémentation et mesures de durcissement (§15.5) et documentées explicitement dans `README.md` et `SPEC.md`.
- La gestion headless des requêtes interactives d’approbation dans l’adaptateur Codex (refus immédiat `decline` pour éviter tout blocage selon `SPEC.md` §10.5) est conservée inchangée.
