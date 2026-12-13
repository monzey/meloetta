# Recherche — Configurer le mode et le modèle Antigravity

## Validation des champs

**Décision** — Utiliser deux chaînes optionnelles dans le profil typé. Valider le mode dans le chargeur et vérifier que le modèle contient au moins un caractère hors espace.

**Motif** — Le mode est une liste fermée définie par le ticket. Antigravity connaît les modèles disponibles pour le compte et la version de CLI utilisés.

**Option examinée** — Une liste locale de modèles nécessiterait de synchroniser deux catalogues et limiterait les modèles personnalisés.

## Rechargement

**Décision** — Réutiliser la construction de l’adaptateur dans `src/main.rs` et le rechargement transactionnel de `src/orchestrator.rs`.

**Motif** — Le chargeur et la fabrique valident le nouveau workflow avant son remplacement. Chaque tentative reçoit les réglages de l’adaptateur en vigueur à son lancement.

**Option examinée** — Relire le workflow depuis l’adaptateur donnerait deux sources de configuration pour une tentative.

## Interface Antigravity

**Décision** — Transmettre les champs définis par les drapeaux standard. Documenter la sélection locale, le sandbox terminal, les restrictions de compte et le repli de la CLI pour `auto`.

**Motif** — La référence de la CLI décrit `--mode` et `--model`. La documentation des modes précise la prise en charge d’`auto` à partir de la version 1.3.5 sur Linux et macOS, et 1.4.4 sur Windows. [Référence](https://antigravity.google/docs/cli/reference/#command-line-flags), [modes d’exécution](https://antigravity.google/docs/cli/modes/).

**Option examinée** — Modifier les réglages locaux de la CLI affecterait les autres usages d’Antigravity sur la machine.
