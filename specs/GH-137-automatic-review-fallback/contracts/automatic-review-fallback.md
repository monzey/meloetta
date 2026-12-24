# Contrat — `github_publish.review.automatic.fallback`

Le bloc reste facultatif. Sans `fallback`, le document déjà accepté le reste.

```yaml
github_publish:
  review:
    automatic:
      agent: codex
      fallback: [grok]
      max_rounds: 3
      instructions: |
        Compare le diff aux critères du ticket.
```

| Document | Résultat |
| --- | --- |
| `fallback` absent ou `[]` | Accepté. Préférence = `agent` seul. |
| `fallback` liste d’agents distincts, tous présents dans `agent.kind` ou `agent.fallback`, aucun égal à `automatic.agent` | Accepté. Préférence = `agent` puis cette liste. |
| Agent inconnu, doublon, ou agent non configuré | Rejeté au chargement du workflow. |

Pendant une revue automatique :

| Situation | Effet observable |
| --- | --- |
| Le premier agent de la préférence qui peut publier n’est pas suspendu | La revue est lancée sur cet agent. |
| Un agent précédent est suspendu et un suivant compatible est libre | La revue part sur le suivant sans attendre le reset. La tentative reprend depuis l’agent suspendu pour `agent_quota_exhausted`. |
| Un repli ne peut pas publier | Il n’est ni lancé ni utilisé pour l’échéance. |
| Tous les agents compatibles de la préférence sont suspendus | `agent_quota_wait` jusqu’à l’échéance la plus proche parmi eux. Un agent hors préférence ne raccourcit pas cette attente. |
| Quota puis accord, borne à 1 | La revue a bien eu lieu sur le repli. L’accord permet la remise. Le quota n’a pas bloqué la pull request. |
