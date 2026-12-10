# Spécification — Reprendre un ticket après épuisement d’un quota

**Branche** — `meloetta/GH-28` · **Date** — 2026-12-10 · **Ticket** — GH-28

[Symphony](../../SPEC.md) §§ 3.2, 5.3, 6, 7.4, 8, 10.3, 13 et 17.

## Scénarios utilisateur et tests

### US1 — Poursuivre la tentative dans la même copie (P1)

L’opérateur configure l’ordre de préférence. Si l’agent actif signale un quota épuisé, un autre agent disponible poursuit le ticket dès l’arrêt de la tentative précédente.

**Test indépendant** — Le premier agent prépare un commit et laisse un fichier modifié avant de signaler le quota. Le second démarre dans la même copie, voit les deux et poursuit avec les instructions du workflow.

### US2 — Attendre la prochaine disponibilité (P1)

Si chaque agent compatible a épuisé son quota, le ticket attend la première échéance. Un quota sans date permet une nouvelle vérification après un délai. Les quotas s’appliquent aux nouvelles tentatives de tous les tickets du workflow.

**Test indépendant** — Simuler deux échéances différentes et vérifier que le ticket attend la plus proche. Simuler un quota sans date et vérifier le délai. Comparer avec un refus, un problème d’authentification et une indisponibilité ordinaire.

### US3 — Poursuivre la publication et la revue (P1)

Après la bascule, un agent capable utilise la copie active et les références de publication du ticket. Une fin limitée aux modifications laisse la publication à un agent compatible si elle est requise. La validation CI continue à conditionner la remise.

**Test indépendant** — Simuler une bascule avec une PR brouillon existante. Reprendre le SHA dans la même copie, récupérer la même PR, attendre la réussite de la CI et vérifier qu’une seule PR existe.

### Cas limites

- Sans agent de secours, Codex reste l’unique agent. Son quota suspend le ticket jusqu’à l’échéance.
- Un ticket retiré ou fermé durant l’attente suit les règles existantes de réconciliation.
- Une fin locale sans publication requise conserve la remise à l’opérateur.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le workflow définit l’ordre des agents. Les configurations existantes à un agent restent valides, avec Codex par défaut.
- **FR-002** — Seul un signal explicite de quota suspend l’agent au niveau du workflow. L’échéance annoncée est respectée et un délai de vérification s’applique sans échéance exploitable. Les erreurs ordinaires suivent leur traitement habituel.
- **FR-003** — La bascule reprend l’étape active dès l’arrêt précédent, sans délai de relance ordinaire. Le chemin de la copie, les modifications et les commits sont conservés.
- **FR-004** — Si tous les agents compatibles sont suspendus, le ticket attend la prochaine disponibilité compatible et son éligibilité est vérifiée avant sa relance.
- **FR-005** — La publication et la remise exigées conservent leurs conditions et utilisent les références du ticket. Un passage entre agents ne crée aucune seconde PR pour la même branche.
- **FR-006** — Les journaux et le tableau de bord indiquent l’agent, le motif de bascule ou d’attente et l’échéance lorsqu’elle est connue.

### Entités principales

- **Disponibilité d’un agent** — Agent et échéance de réinitialisation ou de nouvelle vérification.
- **Reprise du ticket** — Copie de travail, étape à poursuivre et agent de la tentative précédente.

## Critères de réussite

- **SC-001** — Avec un agent disponible, la reprise intervient sans attendre le délai d’un échec ordinaire et utilise le même chemin et le même contenu.
- **SC-002** — Sans agent compatible disponible, zéro tentative avant la première échéance, puis reprise par un agent disponible.
- **SC-003** — Après reprise d’une publication, une seule PR existe et elle devient prête uniquement après la réussite de la CI requise pour le SHA publié.
- **SC-004** — Les vues d’exécution et d’attente permettent d’identifier la bascule et la prochaine échéance dans les scénarios de test.

## Hypothèses

Les agents configurés utilisent les comptes déjà associés à leurs exécutables. La suspension d’un agent est conservée pendant la durée de vie du service. Les références Git et GitHub restent récupérables par les mécanismes de reprise existants. L’adaptateur Antigravity et son accès aux outils de publication et de revue proviennent de GH-26 et GH-29.
