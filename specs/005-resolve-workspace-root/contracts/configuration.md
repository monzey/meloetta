# Contrat de configuration et lancement GH-10

`meloetta --workflow ../config/WORKFLOW.md` sélectionne le fichier indiqué. Sans option,
Meloetta sélectionne `WORKFLOW.md` depuis le répertoire courant.

Dans le bloc `workspace`, `root: copies` désigne `copies` dans le dossier du fichier sélectionné.
Une racine absolue conserve son emplacement. Les deux chemins locaux `root` et `source`
acceptent `~` comme premier composant et des références `$VAR`. Un chemin source relatif
est interprété depuis le répertoire courant. Une référence absente ou vide donne un diagnostic
de démarrage avec le nom du champ. Les tests vérifient les contrôles de chemin après expansion.

Voir les [scénarios](../spec.md) et le [modèle de chemins](../data-model.md).
