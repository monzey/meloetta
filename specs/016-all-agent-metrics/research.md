# Recherche — Métriques de tous les agents

## Normalisation d’Antigravity

**Décision** — Cumuler les mesures par index d’étape et retenir le maximum de chaque compteur pour les mises à jour successives d’une même étape. Rapprocher le cumul des étapes du résultat terminal, compteur par compteur. Une mesure sans index peut fournir un minimum observable. [Mode headless d’Antigravity](https://antigravity.google/docs/cli/headless/)

**Raison** — `step_update.usage` décrit chaque étape et `result.usage` fournit le total de la conversation. La projection active bénéficie des étapes, y compris si le résultat est absent ou partiel.

**Options examinées** — Attendre la fin de l’exécution retarde les métriques. Additionner les étapes au résultat compte deux fois la même consommation.

## Cumuls et observation

**Décision** — Faire des cumuls par agent la source unique des totaux. Ajouter la durée active avec l’horloge monotone au moment de la projection. Conserver `codex_totals` en API v1.

**Raison** — Cela préserve le contrat recommandé par Symphony et évite la divergence de deux séries de compteurs. Le front prolonge la durée pendant une connexion active.

**Options examinées** — Maintenir des totaux en double ou programmer un battement SSE uniquement pour la durée.
