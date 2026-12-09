# Contrat opérateur — WORKFLOW.md

Le chemin par défaut ou fourni par `--workflow` reste la source après le démarrage. Les validations de la configuration et des intégrations s’appliquent au démarrage et à chaque contenu nouveau.

Une erreur de démarrage déclenche `startup_failed`. Une erreur en fonctionnement déclenche `workflow_reload_failed` avec le chemin et le diagnostic. Le processus garde sa dernière configuration valide pour réconcilier et suspend les lancements jusqu’à une lecture valide.

Une configuration valide change le prompt et les réglages des futurs lancements. Les sessions déjà ouvertes conservent les paramètres et outils associés à leur lancement.
