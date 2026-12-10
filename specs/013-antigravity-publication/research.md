# Recherche — Publication Antigravity

## Transport

Le [mode headless NDJSON](https://antigravity.google/docs/cli/headless/) fournit le prompt et les événements. La commande locale utilise le mécanisme de commandes déjà disponible dans Antigravity et renvoie immédiatement un résultat à l’agent. Le socket Unix est créé dans un sous-répertoire privé temporaire, propre à la tentative. Cela évite de modifier les [fichiers MCP d’Antigravity](https://antigravity.google/docs/cli/mcp/), qui sont partagés avec un projet ou un compte, et permet des appels synchrones de lecture et de remise pour la même tentative.

## Reprise

Le backend de GH-12 et GH-15 retrouve la branche et la PR à partir du ticket et vérifie leur périmètre et leur état. Il ne dépend pas de l’identité de l’agent ayant créé le commit ou la PR. On partage aussi les transitions de remise Codex pour conserver les conditions de CI et de routage. GH-28 reste responsable de la sélection du moteur.
