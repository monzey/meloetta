# Plan — Arrêt progressif pour les redémarrages de maintenance

**Ticket** : GH-97 · **Date** : 2026-12-13 · [Spécification](spec.md)

## Résumé

Faire converger `SIGUSR1` et la commande HTTP vers une demande irréversible pour
la durée du processus. L’orchestrateur suspend la planification, termine les
tentatives déjà lancées, puis ferme le service après persistance.

## Contexte technique

- Rust (édition 2024), Tokio et Axum existants sur les plateformes Unix prises
  en charge. Aucune dépendance supplémentaire.
- État durable dans les fichiers de reprise et d’observabilité existants, sans
  changement de format.
- Tests Cargo dans devenv quand il est accessible. Routeur Axum en mémoire,
  agents de test, trackers locaux et signal envoyé à un processus isolé.
- Le serveur HTTP termine l’envoi de l’accusé de réception avec une attente
  bornée. L’arrêt immédiat reste prioritaire.

## Constitution

- I. `SPEC.md` §7 et §8 préservent la planification centralisée et la
  réconciliation. §13.7 et §14.4 justifient le déclenchement natif et la surface
  HTTP optionnelle.
- II–III. Rust, Cargo et l’environnement devenv du projet sont réutilisés.
- IV. Les décisions restent dans l’orchestrateur. Les adaptateurs reçoivent
  une décision de continuation via le canal d’événements existant.
- V. Les tests couvrent les deux entrées, la concurrence avec les relances,
  le tour suivant, la réconciliation, l’escalade et les réponses HTTP.

## Structure et phases

- Préparation et décisions dans [research.md](research.md).
- Conception de l’état dans [data-model.md](data-model.md) et des interfaces
  dans [contracts/drain.md](contracts/drain.md).
- `src/main.rs` reçoit le signal et coordonne la fermeture HTTP.
- `src/orchestrator.rs` traite la demande avant les événements ordinaires,
  puis continue à réconcilier les tentatives actives. Une relance en cours de
  traitement peut être différée en conservant son entrée de reprise.
- `src/agent.rs` et `src/adapters/{codex,antigravity,claude,grok}.rs` partagent
  le résultat de fin de tour. Codex honore la décision avant sa continuation.
- `src/dashboard.rs` valide la commande, attend la confirmation de
  l’orchestrateur et diffuse le champ d’état.
- Les scénarios de [quickstart.md](quickstart.md) valident l’ensemble.

La revue de la conception confirme les cinq principes. Le tableau de bord ne
participe pas aux décisions de lancement. Les tests utilisent les mêmes
interfaces qu’en exécution normale.
