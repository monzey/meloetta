# Recherche — Activité Antigravity en direct

- Le [protocole headless de Google][agy] décrit les fragments `text_delta`
  ordonnés, les réponses courtes en un seul `DONE` et la réponse du résultat.
  L’index natif sépare les réponses entrelacées. L’événement d’activité existant
  sait transporter un compte rendu sans nouvelle entrée dans la timeline.
- La documentation décrit `tool_name`, les paramètres et le résultat de
  `tool_info`, ainsi que les métadonnées de sous-agents. La projection utilise
  une sélection de champs et les assainisseurs existants avant l’affichage.
- Le flux documente `usage.thinking_tokens`. La [demande amont de texte
  de réflexion][thinking] confirme la différence entre le compteur et le texte
  disponible dans les réponses. Les variantes explicites restent reconnues.

[agy]: https://antigravity.google/docs/cli/headless/
[thinking]: https://github.com/google-antigravity/antigravity-cli/issues/394
