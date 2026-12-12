# Contrat Claude

Le bloc YAML `claude` est optionnel. `executable` vaut `claude`, `turn_timeout_ms` vaut `3600000`, `stall_timeout_ms` vaut `300000`. Les options `model` et `permission_mode` sont omises par défaut. Les paramètres et l’exécutable sont validés pour toute sélection active.

L’entrée CLI est le prompt UTF-8. La sortie est constituée d’objets JSON par ligne. `system/init` identifie la session, `assistant` et `user` contiennent les activités, et `result` rapporte la fin, l’usage et la durée du fournisseur. Les trames partielles donnent un signe d’activité. `rate_limit_event` avec `status: rejected` indique le quota. Les lignes stderr restent séparées.

Le canal de publication fournit `github_publish` et, lorsque la revue est configurée, `github_review_feedback` et `github_handoff`. Il ne passe aucun jeton GitHub au processus enfant. Une réussite locale compatible avec la configuration est persistée dans la copie par l’orchestrateur.
