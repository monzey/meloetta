Instance → workflows par rang et préfixe → tentatives, relances et résultats. Un ticket peut avoir activité, revue et fichiers. Calculer les proportions Git sur la somme des changements, piste vide si zéro.

La tentative expose max_turns. Le dernier essai terminé fournit last_attempt (agent_kind et seconds_running) dans la projection et l’historique. Une ancienne entrée peut omettre ce champ.

Le catalogue ajoute par workflow `next_retry_at`, `ci_ok` et `failed_identifier`. Ces champs sont nuls ou à zéro quand l’historique ne les fournit pas.
