# Contrat — Sélection et exécution d’Antigravity CLI

```yaml
agent:
  kind: antigravity
antigravity:
  executable: agy
  turn_timeout_ms: 3600000
  stall_timeout_ms: 300000
```

Le moteur par défaut est `codex`. Les valeurs ci-dessus sont les défauts Antigravity. `executable` accepte un nom sur le PATH ou un chemin absolu. La sélection et le précontrôle s’appliquent aux futures tentatives lors d’un rechargement valide. Avec Antigravity, la présence de `github_publish` invalide le workflow, avec ou sans bloc `review`.

Une tentative envoie un message utilisateur en `stream-json` et ferme stdin. La configuration locale Antigravity définit les permissions. Le service transmet une liste limitée de variables pour le lancement, la session locale et TLS, en retirant aussi la variable configurée comme jeton de suivi. Les sorties brutes restent privées. Le journal et le tableau de bord exposent des codes de résultat, dont `antigravity_authentication_required`, `antigravity_permission_denied`, et `local_handoff` pour la remise.

La ligne active du tableau de bord expose `agent_kind` et `tokens: null` pour Antigravity. L’agrégat `codex_totals` concerne les tentatives Codex.

La remise suspend l’admission de la copie via `.git/meloetta-local-handoff`. Le réarmement retire uniquement ce marqueur et autorise une nouvelle conversation dans la copie existante. Les règles du tracker et du nettoyage continuent de s’appliquer.
