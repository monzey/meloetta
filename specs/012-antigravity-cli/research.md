# Recherche — Antigravity CLI

## Processus

Un lancement direct sans shell utilise le [protocole headless officiel](https://antigravity.google/docs/cli/headless/#stream-prompts-from-stdin). Meloetta envoie un événement utilisateur puis ferme stdin, ce qui termine le processus après son résultat. La variante `-p` impose une limite système aux arguments et rend le prompt visible dans la ligne de commande. Les permissions locales restent celles du CLI. Meloetta transmet un environnement restreint qui permet l’authentification locale mise en cache.

## Résultat

Un résultat `SUCCESS` et une sortie à zéro sont nécessaires. Les erreurs des outils sont structurées dans le flux. Google documente aussi un refus par politique annoncé sur stderr, compatible avec une sortie à zéro. L’adaptateur examine les deux canaux jusqu’à leur fin. Il remonte des codes stables et garde les charges brutes hors des journaux.

## Reprise

Symphony prévoit une continuation habituelle. GH-26 demande une remise locale avec suspension explicite. Un marqueur dans les métadonnées Git de la copie survit au redémarrage et n’apparaît pas dans les changements du ticket. Le retrait du marqueur par l’opérateur autorise le travail à partir de la même copie. Le CLI permet la reprise d’une conversation par identifiant, mais cette version se limite à reprendre les fichiers présents.

## Mesures

Le CLI expose des compteurs propres au modèle. Ils ne sont pas agrégés aux métriques Codex. L’état actif Antigravity indique que les compteurs Codex sont indisponibles pour cette tentative.
