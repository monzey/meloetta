# Spécification — Publier une pull request depuis Antigravity

**Branche** — `meloetta/GH-29` · **Date** — 2026-12-10 · **Statut** — Implémentée dans la copie GH-29

**Entrée** — GH-29, après GH-26 et GH-12. [Symphony](../../SPEC.md) §§ 2.2, 3.2–3.3, 5.3, 9.2, 10.5, 11.5, 13 et 17.5.

## Scénarios utilisateur et tests

### US1 — Publier un commit validé avec Antigravity (P1)

L’opérateur active la publication sur un workflow Antigravity. Une demande explicite renvoie le lien d’une PR ciblant la branche configurée. Une demande de création en brouillon produit un brouillon afin que la CI puisse valider le commit.

**Test indépendant** — Lancer un faux agent dans une copie avec un commit validé. Demander la publication en brouillon et vérifier le lien, le commit et l’état. Avec la publication désactivée, vérifier la remise locale.

### US2 — Reprendre une publication (P1)

Antigravity reprend la copie utilisée par Codex et peut publier le commit déjà préparé. Si la PR existe, l’agent récupère le même lien. Si la remise exige la CI, il peut lire les retours existants et demander le passage en revue après les vérifications.

**Test indépendant** — Publier un commit avec le parcours Codex et rejouer depuis Antigravity dans la même copie. Vérifier le lien, l’unicité de la branche et de la PR, le refus avant la réussite de la CI et la remise après réussite.

### US3 — Diagnostiquer un échec et isoler les accès (P1)

L’agent reçoit un diagnostic exploitable si la demande est invalide ou si GitHub échoue. L’opérateur peut rejouer la demande sans refaire le commit. Les accès GitHub restent dans Meloetta.

**Test indépendant** — Demander un SHA différent de HEAD, faire échouer la création de PR après le push, puis rejouer avec le commit conservé. Vérifier l’absence des accès de lecture et d’écriture dans l’environnement de l’exécutable.

### Cas limites

- Une tentative sans publication configurée conserve le parcours de remise locale. Avec publication configurée, une fin sans publication réussie ne suspend pas la copie comme une remise locale.
- Une demande hors tentative active est refusée. Une PR fermée, fusionnée ou hors périmètre suit les refus du mécanisme existant.
- Le passage en revue garde les conditions du workflow. Une publication brouillon ne suffit pas à retirer le label.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Un workflow Antigravity peut activer `github_publish`. Une demande explicite transmet le SHA complet de HEAD, le résumé, les vérifications et, à la création, l’option de brouillon. Le résultat donne le lien de la PR ou l’étape bloquée.
- **FR-002** — Meloetta associe la demande au ticket actif et à sa copie. La publication réutilise les contrôles existants de ticket, de commit, de dépôt et de branches. Seul Meloetta utilise le jeton dédié pour pousser et contacter GitHub.
- **FR-003** — Le rejeu réutilise la branche et la PR ouverte dans le périmètre, quel que soit l’agent qui a préparé le commit ou la PR. Un échec conserve le commit local.
- **FR-004** — En mode revue, Antigravity peut lire les retours ou demander la remise avec les règles existantes. Seul le passage en revue confirmé termine une tentative en attente de CI.
- **FR-005** — Un workflow Antigravity sans publication conserve la remise locale. Les workflows Codex gardent le comportement existant.

### Entités principales

- **Demande de publication** — Commit, résumé, vérifications et choix de brouillon pour le ticket actif.
- **Résultat de publication** — Lien de PR ou action bloquée et motif.
- **Remise en revue** — PR associée au ticket, SHA publié et validation CI selon le workflow.

## Critères de réussite

- **SC-001** — Une demande valide donne une PR sur le commit préparé et la base attendue. Une création demandée en brouillon conserve cet état jusqu’à la remise.
- **SC-002** — Deux demandes valides pour la même copie, dont une après Codex, renvoient le même lien et laissent une seule branche et une seule PR dédiées.
- **SC-003** — Un SHA invalide est refusé avant toute écriture distante. Un échec simulé renvoie l’étape bloquée et permet le rejeu du même commit. Le sous-processus ne reçoit aucun des deux jetons de test.

## Hypothèses et périmètre

Le choix de l’agent de reprise et la détection du quota relèvent de GH-28. GH-29 utilise la copie existante. L’opérateur dispose d’un CLI Antigravity authentifié et d’une identité Git locale.
