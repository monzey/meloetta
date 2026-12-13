# Spécification — Configurer le mode et le modèle Antigravity

**Branche** — `meloetta/GH-67`

**Date** — 2026-12-13

**Entrée** — GH-67 et [Symphony §6.2–6.3 et §17.1](../../SPEC.md)

## Scénarios utilisateur et tests

### US1 — Choisir les paramètres d’exécution (P1)

L’opérateur fixe le mode d’exécution ou le modèle Antigravity dans le workflow partagé.

**Test indépendant** — Lancer une tentative avec les deux champs, avec chacun seul, puis sans les deux. Vérifier les valeurs reçues par Antigravity et les diagnostics pour les configurations invalides.

1. Un mode `accept-edits` ou `auto` explicite prime sur le mode local. Le modèle explicite est transmis tel qu’il est configuré.
2. Chaque champ omis laisse Antigravity appliquer sa sélection habituelle.
3. Un mode vide ou hors de la liste, un modèle vide ou un champ de type incorrect rend le workflow invalide dès son chargement.

### US2 — Appliquer le changement pendant le service (P1)

L’opérateur change les réglages pendant que Meloetta tourne. La prochaine tentative prend en compte la configuration valide observée par le service.

**Test indépendant** — Enregistrer successivement un profil valide, un profil invalide et une correction. Vérifier la réconciliation pendant l’erreur et les réglages de la prochaine tentative après correction, dans le même service.

1. Une configuration valide s’applique aux futures tentatives. Une session déjà lancée conserve les paramètres reçus au démarrage.
2. Une configuration invalide bloque les nouveaux lancements, signale le champ fautif pour les erreurs de valeur et conserve la dernière configuration valide pour la réconciliation.
3. La correction rétablit les lancements sans redémarrage, même si elle restaure exactement le dernier profil valide.

### Cas limites

- `default` et `plan` sont rejetés dans `antigravity.mode`. Pour retrouver la sélection locale, l’opérateur omet le champ.
- Un modèle composé seulement d’espaces est vide. Un modèle inconnu mais non vide relève de la validation de la CLI.
- Les deux champs sont indépendants et s’appliquent aussi lorsque Antigravity est un agent de repli.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Le workflow DOIT accepter les champs optionnels `antigravity.mode` et `antigravity.model` indépendamment.
- **FR-002** — Le chargeur DOIT accepter uniquement `accept-edits` et `auto` pour le mode, et exiger une chaîne non vide pour le modèle lorsqu’il est renseigné.
- **FR-003** — Chaque réglage explicite DOIT être transmis à Antigravity à chaque nouveau lancement. Pour un réglage omis, la CLI DOIT conserver sa sélection habituelle.
- **FR-004** — Le service DOIT appliquer les changements valides aux prochaines tentatives. Une version invalide DOIT produire un diagnostic visible, conserver la dernière configuration valide pour la réconciliation et suspendre les nouveaux lancements jusqu’à correction.
- **FR-005** — La documentation DOIT décrire les deux champs, la priorité du mode explicite, la sélection par la CLI en cas d’omission et les prérequis d’`auto`.

### Entités

- **Profil Antigravity** — Réglages optionnels du mode et du modèle dans le workflow.
- **Configuration active** — Dernière version valide du workflow utilisée par le service.

## Critères de réussite

- **SC-001** — Les deux modes autorisés, les quatre combinaisons de présence des champs et la transmission du modèle sont vérifiables sur un processus de test.
- **SC-002** — Un mode vide, inconnu, `default` ou `plan`, ou un modèle vide sont détectés avant tout lancement.
- **SC-003** — La nouvelle configuration valide atteint la prochaine tentative dans le même service. Une sauvegarde invalide lance zéro tentative et la correction rétablit les lancements.

## Hypothèses

L’installation et l’authentification de la CLI relèvent de l’opérateur. La disponibilité du mode `auto` dépend de la plateforme, du sandbox terminal et du compte utilisé.
