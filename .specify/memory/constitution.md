# Constitution de Meloetta

## Principes fondamentaux

### I. Conformité à Symphony

Meloetta DOIT suivre les exigences normatives de [SPEC.md](../../SPEC.md).
Chaque spécification de fonctionnalité DOIT identifier les exigences Symphony qu’elle couvre.
Les choix que Symphony laisse à l’implémentation DOIVENT être documentés avant leur mise en œuvre.

### II. Implémentation en Rust

Le service d’orchestration et ses adaptateurs internes DOIVENT être écrits en Rust.
Cargo DOIT servir à compiler le service et à exécuter ses tests.

### III. Environnement de développement géré par devenv

La définition de l’environnement de développement DOIT être versionnée et gérée par devenv.
Elle DOIT fournir la chaîne d’outils Rust et les dépendances nécessaires pour compiler et tester
le projet depuis un nouveau checkout.

### IV. Indépendance des intégrations

Le cœur d’orchestration DOIT utiliser des interfaces internes pour communiquer avec le suivi
des tickets et les agents de code. Les API, protocoles et types propres à une intégration DOIVENT
être confinés à son adaptateur. Les règles d’éligibilité, de concurrence, de relance et de
réconciliation DOIVENT pouvoir être testées avec des doubles locaux.

### V. Validation des comportements

Toute modification d’un comportement observable DOIT être couverte par un test automatisé.
Toute modification du cycle de vie d’un ticket, d’un espace de travail ou d’une exécution DOIT
couvrir le scénario nominal et les cas d’échec concernés, en s’appuyant sur la matrice de
validation de [SPEC.md](../../SPEC.md).

## Contraintes techniques

Le plan DOIT justifier toute nouvelle dépendance structurante et préciser la couche qui
l’utilise. Chaque intégration DOIT documenter ses prérequis, sa configuration et sa politique
d’accès, conformément aux exigences opérationnelles de [SPEC.md](../../SPEC.md).

Toute nouvelle fonctionnalité, option de configuration, intégration ou règle opérationnelle
DOIT être documentée dans le guide thématique correspondant sous `docs/` (voir
[AGENTS.md](../../AGENTS.md)). `README.md` DOIT rester une page d’accueil concise
(présentation, installation, démarrage rapide, table des guides vers `docs/` et licence) et
NE DOIT PAS accumuler de documentation de référence détaillée.

## Flux de développement

Chaque fonctionnalité DOIT disposer d’une spécification, d’un plan et de tâches préparés avec
Spec Kit avant son implémentation. Le plan DOIT vérifier sa conformité à cette constitution.
La revue DOIT vérifier cette conformité et la réussite des tests applicables dans
l’environnement devenv.

## Gouvernance

Cette constitution s’applique aux spécifications, aux plans et aux revues de Meloetta.
Tout amendement DOIT documenter sa motivation et ses effets sur les travaux en cours, puis être
approuvé par la personne qui maintient le projet. Un amendement incompatible DOIT préciser la
migration requise.

La version suit SemVer. Une suppression ou redéfinition incompatible d’une règle incrémente
la version majeure. Un ajout ou élargissement substantiel incrémente la version mineure.
Une clarification sans changement de règle incrémente le correctif.

**Version**: 1.1.0 | **Ratified**: 2026-12-07 | **Last Amended**: 2026-12-23
