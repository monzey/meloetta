# Contrat — Version CLI et release

- `meloetta --version` et `meloetta -V` écrivent `meloetta <version>\n` sur la sortie
  standard, laissent la sortie d’erreur vide et renvoient le code `0`.
- Le service démarre selon les règles de sélection du workflow existantes. L’action de
  version termine l’appel aussi tôt que l’aide. Une valeur d’option ou un argument de
  `agent-tool` reste interprété selon son propre contrat.
- Pour chaque tag de release `vX.Y.Z`, le binaire extrait de l’archive doit réussir
  `--version` avec la ligne `meloetta X.Y.Z` avant la publication.
