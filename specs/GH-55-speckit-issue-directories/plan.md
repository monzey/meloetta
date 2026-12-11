# Plan — Dossiers Spec Kit par ticket (GH-55)

**Branche de publication** `meloetta/GH-55`

**Spécification** [spec.md](spec.md)

## Résumé et contexte technique

Réserver `specs/GH-N-<slug>/` aux tickets GitHub dans les scripts Bash de Spec Kit.
Partager la recherche par préfixe de ticket entre création et résolution. La sélection
explicite par chemin permet de reprendre les dossiers historiques. En HEAD détaché,
la création pilotée par le ticket enregistre le chemin dans l’état local existant.

Utiliser Bash, Git et les dépendances Spec Kit déjà présentes. Ajouter un test
d’intégration Cargo qui exécute les scripts dans des clones Git temporaires.

## Vérification de la constitution

Les exigences Symphony applicables sont référencées dans la spec. Le changement
reste dans le prompt du dépôt et les outils locaux, sans modification du service
Rust, de ses adaptateurs ou des frontières d’intégration. Les tests exécutent les
commandes usuelles dans des copies locales, sans accès réseau. Valider via Cargo
dans devenv lorsque disponible. Aucune nouvelle dépendance.

## Structure et phases de conception

- [Recherche](research.md) — convention de préfixe, reprise et résolution de copie.
- [Modèle](data-model.md) — identité du ticket, dossier et sélection locale.
- [Contrat](contracts/selection.md) — création et résolution de la cible.
- [Validation](quickstart.md) — scénarios et commandes de test.

| Zone | Fichiers |
| --- | --- |
| Création et résolution | `.specify/scripts/bash/create-new-feature.sh`, `.specify/scripts/bash/common.sh` |
| Préparation de ticket | `WORKFLOW.md` délègue la sélection au script et la rédaction au skill |
| Vérification des points d’entrée | `tests/speckit.rs`, `.specify/scripts/bash/setup-plan.sh`, `.specify/scripts/bash/check-prerequisites.sh`, `.specify/scripts/bash/setup-tasks.sh`, `.specify/scripts/bash/resolve-template.sh` |

La conception conserve la copie par ticket, réutilise le résolveur de templates et
la sélection locale de Spec Kit, et couvre les scénarios nominaux et d’échec.
Elle satisfait les principes I à V.
