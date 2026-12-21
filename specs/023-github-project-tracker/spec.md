# Feature Specification: Adaptateur tracker GitHub Projects

**Feature Branch**: `023-github-project-tracker`

**Created**: 2026-12-19

**Status**: Draft

**Symphony Scope**: [§1, §4.1–4.2, §5.3.1, §6.2, §8.1–8.6, §10.5, §11.1–11.5, §15 et §17.4](../../SPEC.md)

**Input**: User description: "Intégrer GitHub Projects comme nouveau tracker dans Meloetta, en coexistence avec le tracker GitHub Issues existant. Un même projet GitHub peut regrouper plusieurs dépôts mais chaque workflow filtre les tickets d'un dépôt cible. La remise en revue (handoff) et le signalement de blocage déplacent l'élément vers la colonne Status configurée du projet."

## Clarifications

### Session 2026-12-19

- Q: Lorsque Meloetta démarre une tentative sur une carte placée dans une colonne active, faut-il déplacer automatiquement la carte vers une colonne « en cours » ? → A: Aucune transition automatique au démarrage ; seules la remise en revue (`handoff`) et le blocage définitif déplacent la carte.
- Q: Comment les valeurs d’un champ de priorité optionnel sur le tableau GitHub Projects doivent-elles être converties vers les niveaux de priorité `1` à `4` de Symphony ? → A: Reconnaissance par défaut insensible à la casse (`P0`/`Urgent`/`1` → 1, `P1`/`High`/`2` → 2, `P2`/`Medium`/`3` → 3, `P3`/`Low`/`4` → 4), avec table de surcharge optionnelle dans le workflow ; toute valeur absente ou non reconnue normalise à priorité inconnue (`null`).
- Q: Sur un workflow utilisant GitHub Projects, les sections `github_publish.review` et `github_publish.blocked` doivent-elles piloter exclusivement la colonne `Status` du tableau, ou autoriser aussi la manipulation de labels d’issue en parallèle ? → A: Exclusivement la colonne `Status` sur `github_project` (`review.status` et `blocked.status`, en rejetant `review.label` et `blocked.label` ; `blocked.comment` reste optionnel).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Piloter un workflow depuis un tableau GitHub Projects (Priority: P1)

L’opérateur configure un workflow Meloetta pour lire un tableau GitHub Projects (d’utilisateur ou d’organisation), en indiquant le dépôt cible, les colonnes d’état actives (par exemple `Todo`, `In Progress`) et les colonnes terminales (par exemple `Done`, `Cancelled`). Meloetta ne sélectionne que les issues du dépôt cible présentes dans une colonne active, les traite dans l’ordre de priorité puis d’ancienneté, et arrête ou nettoie les copies lorsque la carte change de colonne.

**Why this priority**: C’est la valeur centrale de la fonctionnalité : permettre de piloter l’orchestrateur par un vrai flux d’états Kanban tout en conservant le tracker GitHub Issues existant intact.

**Independent Test**: Configurer un workflow pointant vers un tableau contenant des issues dans plusieurs colonnes (active, hors routage, terminale), des éléments d’autres dépôts et des brouillons ; démarrer Meloetta et vérifier que seules les issues du dépôt cible dans une colonne active sont traitées, que le déplacement vers une colonne non active interrompt la tentative, et que le déplacement vers une colonne terminale déclenche le nettoyage de la copie.

**Acceptance Scenarios**:

1. **Given** un workflow configuré sur un tableau GitHub Projects avec un dépôt cible, des états actifs et des états terminaux, **When** une issue du dépôt cible est placée dans une colonne active, **Then** Meloetta l’identifie avec un identifiant canonique `GH-<numéro>`, prépare sa copie de travail et lance une tentative d’agent.
2. **Given** un tableau contenant des brouillons de projet, des pull requests et des issues d’un autre dépôt dans une colonne active, **When** Meloetta sonde le tableau, **Then** ces éléments sont ignorés pour ce workflow sans erreur.
3. **Given** une tentative en cours sur une issue du tableau, **When** la carte est déplacée vers une colonne non active ou retirée du tableau, **Then** Meloetta arrête la tentative lors de la réconciliation et conserve la copie (ou la nettoie si la nouvelle colonne est terminale).
4. **Given** des issues éligibles disposant d’une priorité configurée sur le tableau, **When** plusieurs tickets sont candidats au même cycle, **Then** Meloetta les ordonne par priorité croissante (1 à 4 avant les priorités inconnues), puis par date de création et enfin par identifiant.
5. **Given** un workflow existant configuré sur le tracker GitHub Issues historique, **When** Meloetta démarre ou tourne en mode multi-workflows avec un workflow GitHub Projects, **Then** le workflow GitHub Issues conserve intégralement son comportement historique sans modification de sa configuration.

---

### User Story 2 - Remettre en revue et signaler un blocage via la colonne Status (Priority: P1)

L’opérateur active la publication de pull request, la revue et/ou le signalement de blocage sur un workflow piloté par GitHub Projects. Lorsque l’agent termine sa publication et que la CI exigée réussit, la remise en revue marque la PR prête et déplace la carte vers la colonne de statut configurée pour la revue (par exemple `In Review`). Lorsqu’un ticket atteint un échec définitif, Meloetta déplace la carte vers la colonne de blocage configurée (par exemple `Blocked`) et publie un commentaire optionnel sur l’issue.

**Why this priority**: Sans mise à jour de la colonne d’état lors du handoff et du blocage, la carte resterait dans une colonne active et serait relancée indéfiniment par l’orchestrateur.

**Independent Test**: Exécuter un cycle complet de publication + validation CI + remise en revue, puis un scénario d’échec définitif ; vérifier que la carte change vers la colonne de revue dans le premier cas (sans relance immédiate) et vers la colonne de blocage dans le second cas (avec commentaire si activé), et qu’un rejeu de remise après erreur partielle reste idempotent.

**Acceptance Scenarios**:

1. **Given** une issue active publiée en brouillon dont la CI configurée réussit, **When** l’opération de remise en revue est invoquée, **Then** la PR passe prête pour revue et la carte du tableau est déplacée vers la colonne de statut de revue configurée.
2. **Given** une remise en revue dont le passage de PR en prête a réussi mais dont le changement de colonne a échoué, **When** la remise en revue est rejouée pour le même commit, **Then** l’opération constate que la PR est déjà prête, applique le changement de colonne manquant et réussit.
3. **Given** une tentative qui échoue définitivement avec le signalement de blocage configuré sur une colonne cible, **When** le service enregistre le blocage, **Then** la carte est déplacée vers la colonne de blocage configurée (et un commentaire est publié si cette option est activée) afin qu’elle ne soit plus relancée automatiquement.
4. **Given** une PR déjà remise en revue dont la carte est ramenée manuellement par un humain dans une colonne active après des commentaires de revue, **When** le cycle suivant s’exécute, **Then** Meloetta reprend le ticket dans sa copie existante avec le contexte des retours de revue.

---

### User Story 3 - Partager un tableau GitHub Projects entre plusieurs workflows (Priority: P2)

L’opérateur gère un seul tableau GitHub Projects central pour plusieurs dépôts (par exemple `rotom` et `bonsly`) et lance une seule instance Meloetta avec plusieurs workflows pointant sur ce même tableau, chacun filtrant son propre dépôt (et, si besoin, ses propres labels requis).

**Why this priority**: Permet d’unifier le pilotage de plusieurs dépôts dans un seul tableau Kanban sans perdre l’isolation des clones, des copies de travail et des identifiants par dépôt.

**Independent Test**: Lancer Meloetta avec deux workflows pointant sur le même tableau GitHub Projects mais deux dépôts différents, chacun ayant une issue portant le même numéro dans une colonne active ; vérifier que les deux tickets sont traités sans collision ni fausse détection d’ambiguïté.

**Acceptance Scenarios**:

1. **Given** deux workflows partageant le même tableau GitHub Projects mais configurés sur deux dépôts distincts, **When** une issue `#42` de chaque dépôt est placée en colonne active, **Then** chaque workflow traite son propre ticket sans conflit d’identifiant ni blocage d’ambiguïté.
2. **Given** deux workflows partageant le même tableau et le même dépôt cible sans labels distinctifs, **When** une issue correspond aux deux workflows, **Then** Meloetta détecte l’ambiguïté de routage et suspend le lancement jusqu’à résolution.
3. **Given** une tentative ou une relance en attente sur un ticket issu de GitHub Projects, **When** Meloetta redémarre avec les mêmes workflows et racines de copies, **Then** le suivi retrouve l’élément du projet, vérifie son état courant sur le tableau et reprend correctement.

---

### User Story 4 - Appliquer les dépendances, les plafonds par état et la sécurité des accès (Priority: P2)

L’opérateur s’appuie sur les dépendances natives entre issues, les plafonds de concurrence par état (`max_concurrent_agents_by_state`) et la séparation des jetons (lecture du tableau séparée des droits d’écriture de publication/transition).

**Why this priority**: Garantit la parité opérationnelle et sécuritaire avec le profil GitHub Issues existant et exploite pleinement les états multiples du tableau.

**Independent Test**: Configurer un plafond par état différent selon deux colonnes actives et une issue bloquée par une autre issue ouverte ; vérifier que le plafond par colonne est respecté, que l’issue bloquée attend la fermeture de son bloqueur, et que les jetons ne fuitent ni vers les agents ni vers les hooks.

**Acceptance Scenarios**:

1. **Given** deux colonnes actives avec des plafonds de concurrence distincts dans le workflow, **When** plusieurs cartes sont présentes dans chaque colonne, **Then** Meloetta respecte le plafond de chaque colonne indépendamment du plafond global.
2. **Given** une issue active du tableau bloquée par une dépendance encore ouverte, **When** Meloetta évalue l’éligibilité, **Then** l’issue n’est pas lancée tant que tous ses bloqueurs ne sont pas terminaux, et devient éligible au cycle suivant la fermeture du dernier bloqueur.
3. **Given** une configuration invalide du tracker GitHub Projects (champ de statut introuvable, colonne de revue ou de blocage absente du champ de statut, jeton manquant ou sans permission), **When** Meloetta démarre ou recharge le workflow, **Then** le service rejette la configuration avec un diagnostic clair sans exposer de secret.

---

### Edge Cases

- **Élément non éligible sur le tableau** : un brouillon (*DraftIssue*), une pull request ajoutée au tableau, une issue archivée, une issue fermée placée par erreur dans une colonne active, ou une issue sans valeur dans le champ de statut configuré ne doit jamais être lancée.
- **Dépôt d’issue distinct du dépôt de publication** : si le workflow cible un dépôt d’issues central dans le tableau et publie les PRs sur un autre dépôt (`github_publish.repository`), la publication, les retours de revue et la transition de statut sur le tableau doivent chacun cibler la bonne ressource sans confusion.
- **Carte retirée du tableau ou archivée en cours de tentative** : lors du rafraîchissement, l’élément n’est plus visible dans le périmètre actif ; Meloetta interrompt la tentative active sans inventer d’état synthétique.
- **Colonne de revue ou de blocage identique à une colonne active** : la validation de configuration doit rejeter toute colonne de revue ou de blocage qui appartient aux états actifs, afin d’éviter une boucle infinie de relances.
- **Modification du nom ou suppression d’une colonne sur le tableau après démarrage** : si la colonne cible d’une transition n’existe plus au moment du handoff ou du blocage, l’opération échoue proprement avec un diagnostic explicite et sans corruption de l’état local.
- **Pagination volumineuse et limites de débit** : sur un tableau contenant de nombreux éléments, la lecture pagine jusqu’au bout sans perte d’élément ; en cas d’erreur réseau, de réponse incomplète ou de quota épuisé, le cycle de sélection est ignoré et les tentatives en cours sont préservées.
- **Rechargement à chaud du workflow** : modifier les états actifs/terminaux, les labels requis optionnels ou les colonnes cibles (`review.status`, `blocked.status`) s’applique sans redémarrage si le périmètre et le schéma de champs du tracker restent inchangés ; changer de tableau (`owner`, `owner_type`, `project_number`), de dépôt cible (`repository`) ou de définition de champs (`status_field`, `priority_field`, `priority_values`) exige un redémarrage explicite.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Le service MUST prendre en charge un nouveau type de tracker dédié à GitHub Projects dans la configuration de workflow, tout en conservant intégralement le type de tracker GitHub Issues existant (`github`) et sa rétrocompatibilité.
- **FR-002**: La couche de configuration du tracker MUST séparer le contrat générique de Symphony (type de tracker, états actifs, états terminaux, labels requis) de la configuration spécifique à chaque adaptateur, afin qu’un tracker puisse définir ses propres paramètres de périmètre, d’authentification et ses propres règles d’états.
- **FR-003**: Le tracker GitHub Projects MUST permettre de cibler un tableau appartenant à un compte utilisateur ou à une organisation GitHub, identifié par son propriétaire et son numéro de projet, avec un filtre obligatoire sur un dépôt cible (`owner/repository`) par workflow et un jeton résolu côté hôte via une référence `$VAR`.
- **FR-004**: Le tracker GitHub Projects MUST utiliser la valeur d’un champ à sélection unique du tableau (par défaut `Status`, configurable) comme état normalisé (`state`) de chaque ticket, avec comparaison insensible à la casse et sans espaces superflus.
- **FR-005**: Le tracker GitHub Projects MUST exiger des listes non vides et disjointes pour les états actifs et les états terminaux, et MUST autoriser une liste vide pour `required_labels` (qui reste un filtre additionnel optionnel lorsqu’elle est renseignée).
- **FR-006**: Le tracker GitHub Projects MUST normaliser chaque issue éligible du dépôt cible en un ticket Symphony valide : identité stable propre à l’élément du projet (`id`), identifiant canonique `GH-<numéro>`, titre, description, URL, labels normalisés, horodatages, état du tableau, priorité optionnelle mappée sur `1..4` depuis un champ configurable du tableau (reconnaissance par défaut insensible à la casse `P0`/`Urgent`/`1` → 1, `P1`/`High`/`2` → 2, `P2`/`Medium`/`3` → 3, `P3`/`Low`/`4` → 4, avec surcharge optionnelle dans le workflow ; priorité inconnue `null` pour toute autre valeur ou champ absent), indicateur `dispatchable` explicite, et métadonnées non secrètes `native_ref` suffisantes pour les outils natifs.
- **FR-007**: Le tracker GitHub Projects MUST ignorer les éléments du tableau qui ne sont pas des issues rattachées au dépôt cible du workflow (brouillons, pull requests, issues d’autres dépôts, éléments archivés) et MUST marquer comme non éligibles (`dispatchable = false`) les issues qui ne sont pas ouvertes ou qui possèdent un bloqueur actif non terminal.
- **FR-008**: Le tracker GitHub Projects MUST prendre en charge le rafraîchissement direct d’un ensemble de tickets par leur identité d’élément de projet pour la réconciliation des tentatives actives et la reprise après redémarrage, en omettant proprement tout élément retiré du tableau ou devenu hors périmètre.
- **FR-009**: Le tracker GitHub Projects MUST lire les dépendances natives (« bloquée par ») des issues actives éligibles avec la même sémantique que le profil GitHub Issues existant (attente tant qu’un bloqueur est actif, gestion sûre des erreurs et quotas).
- **FR-010**: La publication et les outils natifs de revue MUST fonctionner avec les tickets issus de GitHub Projects sans supposer que le périmètre du tracker est lui-même un nom de dépôt `owner/repository`, en résolvant le dépôt cible de l’issue et de la PR depuis la configuration du workflow et `native_ref`.
- **FR-011**: Lorsque la revue est activée sur un workflow GitHub Projects, l’opération de remise en revue MUST vérifier la publication, la fusionnabilité et la réussite de la CI comme dans le profil existant, marquer la PR prête pour revue, et déplacer l’élément du tableau vers la colonne de statut de revue configurée (`status`, qui ne doit appartenir ni aux états actifs ni aux états terminaux). Sur ce tracker, la configuration de revue par label (`label`) MUST être rejetée. Le rejeu sur le même commit MUST rester idempotent. Le service MUST NOT effectuer de transition automatique de colonne au démarrage d’une tentative.
- **FR-012**: Lorsque le signalement de blocage définitif est activé sur un workflow GitHub Projects, le service MUST déplacer l’élément du tableau vers la colonne de statut de blocage configurée (`status`, qui ne doit appartenir ni aux états actifs ni aux états terminaux afin de préserver la copie locale pour diagnostic ou relance) et publier un commentaire de blocage sur l’issue si l’option `comment` est activée. Sur ce tracker, la configuration de blocage par label (`label`) MUST être rejetée.
- **FR-013**: Le service MUST respecter les limites de débit et la pagination complète du fournisseur, ne jamais retourner de liste partielle en cas d’erreur de lecture, et exposer des diagnostics mappés aux catégories stables de Symphony §11.4.
- **FR-014**: Les jetons d’accès au projet et à la publication MUST rester confinés côté hôte et être retirés de l’environnement transmis aux agents et aux hooks, conformément à Symphony §15.
- **FR-015**: Le mode multi-workflows MUST permettre de faire coexister des workflows GitHub Issues et GitHub Projects dans la même instance, ainsi que plusieurs workflows partageant le même tableau GitHub Projects sur des dépôts distincts sans collision de périmètre ni fausse ambiguïté.
- **FR-016**: Un profil documentaire dédié au tracker GitHub Projects (configuration, permissions minimales de jeton, normalisation, transitions de statut, limites et diagnostics) MUST être publié dans la documentation du projet, et la documentation générale MUST être mise à jour.

### Key Entities *(include if feature involves data)*

- **Tableau GitHub Projects (Project Scope)** : Périmètre de suivi identifié par un propriétaire (utilisateur ou organisation) et un numéro de projet, associé à un champ d’état à sélection unique et, optionnellement, un champ de priorité.
- **Élément de projet (Project Item)** : Entrée d’un tableau liant une issue GitHub précise à des valeurs de champs personnalisés (`Status`, `Priority`). Son identité stable sert d’`id` de dispatch dans l’orchestrateur.
- **Ticket normalisé** : Représentation commune utilisée par l’orchestrateur, les prompts, le tableau de bord et la reprise, combinant les données de l’issue GitHub (`GH-<numéro>`, titre, corps, labels, dépendances) et les champs du tableau (`state`, `priority`, `native_ref`).
- **Transition de statut** : Action exécutée côté hôte lors de la remise en revue ou d’un blocage définitif pour affecter une option cible du champ d’état à un élément de projet donné.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100 % des workflows GitHub Issues existants continuent de démarrer, de valider leur configuration et de passer leur suite de tests sans aucune modification.
- **SC-002**: Un opérateur peut basculer un projet vers un tableau GitHub Projects en configurant uniquement son fichier `WORKFLOW.md` et ses variables de jetons, sans outil externe ni script manuel de synchronisation de labels.
- **SC-003**: Dans un tableau contenant simultanément des issues du dépôt cible, des issues d’autres dépôts, des brouillons et des pull requests, 100 % des lancements concernent exclusivement des issues ouvertes du dépôt cible situées dans une colonne active et sans bloqueur ouvert.
- **SC-004**: 100 % des remises en revue réussies et des blocages définitifs configurés déplacent la carte hors des colonnes actives vers la colonne cible attendue, empêchant toute relance automatique immédiate non désirée.
- **SC-005**: Deux workflows partageant un même tableau GitHub Projects sur deux dépôts différents traitent en parallèle deux issues portant le même numéro avec 0 collision de copie de travail, de branche, de suivi de revue ou de route du tableau de bord.
- **SC-006**: Les délais de détection d’un changement de colonne (mise en pause, reprise après revue, nettoyage terminal) respectent la cadence de sondage configurée (`polling.interval_ms`) dans 100 % des cycles réussis.

## Assumptions

- Un tableau GitHub Projects v2 est utilisé (les anciens Projects classiques dépréciés sont hors périmètre).
- Chaque workflow Meloetta cible exactement un dépôt Git local (`workspace.source`) et donc un seul dépôt d’issues filtré dans le tableau ; le routage multi-dépôts depuis un tableau central s’opère en déclarant plusieurs workflows dans la même instance Meloetta.
- Le champ d’état par défaut sur le tableau est nommé `Status` (personnalisable dans le workflow). Le champ de priorité est optionnel (par exemple `Priority`) ; lorsqu’il est configuré, ses valeurs sont mappées de manière documentée vers les niveaux `1..4` de Symphony.
- Le service ne force pas automatiquement de transition de colonne au démarrage d’une tentative (par exemple de `Todo` vers `In Progress`) : conformément à Symphony §1 et §11.5, l’orchestrateur reste un lecteur/ordonnanceur, tandis que les transitions pilotées par le service couvrent la remise en revue (`handoff`) et le signalement de blocage définitif.
- L’utilisation de la remise en revue ou du blocage par colonne de statut requiert un jeton de publication disposant des droits d’écriture sur le projet en plus des droits existants sur le dépôt ; la lecture seule du tableau reste possible avec un jeton en lecture seule.
- Les routes du tableau de bord (`/api/v1/{identifier}`) restent inchangées puisque chaque workflow filtre un dépôt unique et conserve des identifiants `GH-<numéro>` sans barre oblique.
