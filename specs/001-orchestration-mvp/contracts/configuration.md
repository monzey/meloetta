# Contrat de lancement et de configuration

`meloetta [--workflow <chemin>]` exécute le service au premier plan. Le chemin par défaut est
`WORKFLOW.md` dans le répertoire courant. Une erreur de démarrage produit un diagnostic et un
code de retour non nul. SIGINT et SIGTERM arrêtent les nouveaux lancements et ferment la session
éventuelle avant la sortie.

## Profil du MVP

```yaml
---
tracker:
  kind: github
  provider:
    repository: example/meloetta-fixture
    token: $MELOETTA_GITHUB_TOKEN
  required_labels: [meloetta]
  active_states: [open]
  terminal_states: [closed]
polling:
  interval_ms: 30000
workspace:
  root: /chemin/espaces-meloetta
  source: /chemin/depot-local-de-test
agent:
  max_concurrent_agents: 1
  max_turns: 1
  max_retry_backoff_ms: 300000
codex:
  command: codex app-server
  read_timeout_ms: 5000
  turn_timeout_ms: 3600000
---
Pour le ticket {{ issue.identifier }}, applique dans cette copie le changement décrit ci-dessous.

{% if issue.description %}
{{ issue.description }}
{% else %}
Aucune description fournie. Signale les informations nécessaires avant de modifier le dépôt.
{% endif %}
```

- `tracker.provider.repository` désigne un dépôt GitHub.com unique. `token` référence
  une variable d’environnement non vide. Le profil exige au moins une étiquette de routage.
- `workspace.source` est l’extension locale du MVP. Elle désigne un dépôt local approuvé avec
  un commit courant valide. Les chemins effectifs sont absolus et la racine des copies est
  distincte du dépôt source, hors de celui-ci.
- Les délais doivent être positifs. Le profil impose un créneau et un tour par tentative.
  Les continuations après fin normale ouvrent une nouvelle tentative sur la même copie.
- Les clés reconnues qui demandent un comportement hors MVP, comme un hook actif,
  donnent une erreur de configuration. L’agent est lancé avec un profil fixe
  d’approbation et de sandbox décrit dans les contrats d’intégration.
- Les journaux JSON contiennent l’événement, l’horodatage, le résultat, le motif et les
  identifiants disponibles du ticket, de la tentative et de la session. Ils excluent les
  secrets, le contenu intégral du ticket et les échanges bruts de l’agent.
