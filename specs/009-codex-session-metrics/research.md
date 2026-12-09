# Décisions de conception — GH-11

## Sources des compteurs

**Décision** — Utiliser `thread/tokenUsage/updated` et le total explicite du wrapper `codex/event/token_count`. Lire les notifications au même point que l’activité pour les prendre en compte pendant les appels et pendant les tours. Filtrer les compteurs par fil actif.

**Justification** — Ces champs représentent un cumul par fil. L’événement de fin de tour sert au cycle d’exécution. Une carte générique de consommation peut décrire une réponse individuelle.

**Autre approche examinée** — Cumuler les valeurs du dernier tour. Un événement de limite peut répéter ces valeurs et provoquer un double comptage. [Guide de comptabilisation Symphony](https://github.com/openai/symphony/blob/main/elixir/docs/token_accounting.md)

## Référence et durée

**Décision** — Conserver le maximum par champ et par tentative, chaque worker démarrant un nouveau fil. Mesurer la durée avec l’horloge monotone du lancement jusqu’à l’émission de la fin par le worker.

**Justification** — Une livraison répétée ou en retard laisse le cumul correct. L’horodatage de fin fourni par le worker évite d’inclure l’attente dans la file de l’orchestrateur.

**Autre approche examinée** — Réinitialiser la référence à chaque tour ou mesurer la durée à la réception de la fin. Le fil reste le même sur plusieurs tours et la réception peut être retardée.

## Limites et observation

**Décision** — Retenir le dernier objet de limite présent dans une notification dédiée ou de comptage. Publier les métriques aux mises à jour et fins de tentative dans les journaux existants.

**Justification** — Le contrat demande la dernière valeur transmise. Les journaux suffisent aux opérateurs et aux tests simulés.

**Autre approche examinée** — Interroger activement le compte ou ajouter une interface de suivi. Les événements et la journalisation existants fournissent les données attendues. [Protocole app-server Codex](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/src/protocol/v2/account.rs)
