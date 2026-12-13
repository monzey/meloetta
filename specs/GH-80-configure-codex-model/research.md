# Recherche — Modèle Codex

## Sélection du modèle dans le protocole

**Décision** — Transmettre la chaîne en `thread/start.params.model` à l’ouverture du fil.

**Justification** — Le schéma généré avec `codex app-server generate-json-schema` par Codex CLI 0.177.4 contient une propriété optionnelle `model` (chaîne ou `null`) dans `v2/ThreadStartParams.json`. Le guide OpenAI utilise `thread/start` pour choisir le modèle du fil, puis `turn/start` pour envoyer le message. [Guide OpenAI sur Codex app-server](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server).

**Alternative étudiée** — Le schéma `v2/TurnStartParams.json` expose aussi `model` pour surcharger le choix à partir d’un tour. Le workflow fixe le modèle dès l’ouverture du fil pour l’ensemble de la session.

## Validation et rechargement

**Décision** — Accepter l’omission et `null`, refuser les valeurs non textuelles et les chaînes vides après vérification des blancs. Transmettre les chaînes valides telles quelles et laisser Codex décider de leur disponibilité.

**Justification** — Cela suit les valeurs optionnelles de `CodexSettings` et accepte les identifiants propres à un fournisseur. Le désérialiseur strict existant distingue un scalaire numérique ou booléen d’une chaîne. `reload_workflow` charge et valide le nouveau workflow avant de remplacer les intégrations. En cas d’erreur, il conserve la dernière configuration, journalise l’échec et empêche les nouveaux départs jusqu’à correction.

**Alternative étudiée** — Une liste locale d’identifiants serait liée au fournisseur, au compte et à la version de Codex. Lancer une requête de découverte à chaque rechargement ajouterait une dépendance opérationnelle à une validation de forme.
