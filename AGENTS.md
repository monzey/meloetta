# Conventions du dépôt Meloetta

Ce dépôt est un orchestrateur Rust conforme à [SPEC.md](SPEC.md) et à la constitution
[`.specify/memory/constitution.md`](.specify/memory/constitution.md).

## Documentation

- **`README.md` reste une page d’accueil concise** (présentation, installation,
  démarrage rapide, table des guides vers `docs/` et licence). Ne pas y empiler
  de nouvelles sections de référence ni d’exemples YAML détaillés.
- **Toute nouvelle fonctionnalité, option `WORKFLOW.md`, endpoint HTTP, adaptateur
  ou règle opérationnelle se documente dans le guide `docs/` correspondant** :
  - `docs/operations.md` : multi-workflows, concurrence, hooks, plafond d’échecs,
    `drain`, reprise après redémarrage, dépendances d’issues, notifications `ntfy`.
  - `docs/cli-agents.md` : intégrations d’agents CLI (Antigravity, Grok, Claude Code),
    permissions headless et bascule après quota.
  - `docs/github-publish.md` : publication de PR, forks, règles de branches,
    suivi CI, revue automatique et signalement des blocages.
  - `docs/dashboard.md` : tableau de bord local, API HTTP locale et dépannage.
  - `docs/security.md` : secrets, pièces jointes, sandbox/approbations,
    configuration Codex, durcissement et profil Symphony.
  - `docs/github-adapter-profile.md` / `docs/github-project-adapter-profile.md` :
    détails des adaptateurs GitHub Issues et GitHub Projects v2.
  - `docs/releasing.md` : workflow de release et bump Bonsly.
- Ne modifier `README.md` que si une nouvelle page `docs/` est ajoutée (une ligne
  dans la table `## Documentation`), si le résumé `## En bref` change, ou si
  l’installation / le démarrage rapide change.
