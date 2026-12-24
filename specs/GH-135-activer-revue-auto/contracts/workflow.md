# Contrat: `github_publish.review.automatic` du dépôt

Aligné sur [docs/github-publish.md](../../../docs/github-publish.md). Tracker `github_project` : `status` à la place de `label`.

```yaml
github_publish:
  review:
    status: In Review
    workflow: nix.yml
    automatic:
      agent: codex
      max_rounds: 3
      instructions: |
        Vérifie le diff au regard des critères du ticket et des artefacts
        Spec Kit (`spec.md`, `plan.md`, `tasks.md`). Contrôle la conformité
        à `AGENTS.md`, `SPEC.md` et à la constitution. Signale toute fuite
        de secret, sans en recopier la valeur. Vérifie la couverture de
        tests et que la documentation nouvelle est dans `docs/` plutôt
        que dans `README.md`. Pour chaque correction, indique le fichier,
        le risque et un exemple concret.
```

## Prompt

Dans « Passage en revue », après `github_publish` : si `github_handoff` renvoie `automatic_review_pending`, l’agent développeur termine la tentative afin que Meloetta lance la revue automatique.

Dans « Retours de revue » : les observations d’une revue automatique qui a demandé des corrections sont prises en compte à la reprise.

Les deux phrases restent dans les blocs déjà conditionnés par la revue, pour qu’un workflow sans revue ne les affiche pas.

## Hors contrat

Pas de nouvelle clé YAML. Pas de variable Liquid nouvelle. Pas de modification de `README.md`. `docs/github-publish.md` décrit déjà l’option et n’est pas recopié.
