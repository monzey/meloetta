# Recherche — Pulse Terminal

## Décision : une seule application, deux modes

**Décision** : le bundle Vite actuel est servi sur `/` (hub ou opérations) et sur `/workflows/<rang>/` (opérations). Le mode hub n’est choisi que si le chemin n’est pas un préfixe de workflow et que `GET /api/v1/workflows` répond 200 avec un tableau `workflows`.

**Rationale** : le routeur mono ne doit pas exposer le catalogue. L’identifiant `workflows` tomberait sinon sur le détail de ticket et répond 404, ce qui bascule l’interface en vue opérations.

**Alternatives** : une page HTML séparée pour le hub (rejette la consigne de servir le bundle) ; un attribut injecté dans `index.html` (le fichier est statique et ne connaît pas le mode au build).

## Décision : drain d’instance via le premier workflow

**Décision** : le bouton « Drainer l’instance » envoie `POST /workflows/1/api/v1/drain`.

**Rationale** : `Orchestrator::coordinate` partage déjà le même `DrainHandle`. Le premier workflow suffit. La confirmation est un second clic sur le bouton, annoncée dans une zone `status` / `alert`.

**Alternatives** : un nouveau `POST /api/v1/drain` à la racine (surface supplémentaire non demandée) ; `window.confirm` (bloque l’interface et mal annoncé).

## Décision : créneaux

**Décision** : utilisés = nombre de tentatives actives. Configurés par workflow = `agent.max_concurrent_agents`. Configurés pour l’instance = limite passée à `coordinate`, sinon le maximum du workflow. L’instantané publie `slots` seulement comme ajout. Le catalogue publie les deux niveaux.

**Rationale** : ces nombres existent déjà dans l’orchestrateur. Les ajouter évite à l’interface de les deviner. Les tests actuels qui lisent des champs précis restent valides.

**Alternatives** : afficher uniquement les tentatives actives sans dénominateur (contredit `SLOTS X/Y`).

## Décision : compteurs ready et failed

**Décision** : `ready` = résultats `review_ready`. `failed` du catalogue = résultats `failed` seulement (échecs définitifs). Le filtre et l’indicateur « Échecs » de la vue workflow incluent aussi `retryable_failure`.

**Rationale** : le libellé « Échecs définitifs » du hub est plus étroit que l’indicateur opérationnel historique, qui comptait les deux.

**Alternatives** : un seul compteur pour les deux vues (contredit les deux libellés).

## Décision : activité et secrets

**Décision** : le résumé d’activité reprend `current_activity` déjà assaini (préfixe `$` ou `>` selon le type), sinon la première relance. Le catalogue ne reprend pas `rate_limits`.

**Rationale** : l’assainissement existe déjà sur les activités. Recopier les limites de débit élargirait la surface sans besoin sur le hub ; la vue workflow les affiche déjà.

**Alternatives** : agréger les flux SSE de chaque workflow dans le navigateur sans endpoint (le dépôt, le chemin et la chaîne d’agents ne sont pas dans l’instantané actuel).

## Décision : présentation

**Décision** : tokens CSS dans `dashboard/src/style.css`, composants Solid existants recomposés, libellés courts en capitales pour les statuts codés, compte à rebours `T-MM:SS`. Les tests Node qui figent l’ancien HTML sont alignés sur les nouveaux libellés, pas contournés par du texte caché.

**Rationale** : la direction artistique est le comportement observable. Les compteurs, raisons, durées exactes et rôles ARIA restent couverts.

**Alternatives** : conserver les phrases longues et les capitaliser en CSS seulement (le ticket nomme les libellés courts).
