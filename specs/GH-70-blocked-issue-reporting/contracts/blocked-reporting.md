# Contrat — Signalement de blocage définitif sur GitHub (GH-70)

## 1. Configuration `WORKFLOW.md`

```yaml
github_publish:
  base: main
  blocked:
    label: meloetta-blocked   # optionnel : label posé sur l’issue ouverte
    comment: true             # optionnel (défaut false) : commentaire synthétique dédupliqué
```

- Requiert `github_publish` et le jeton dédié `MELOETTA_GITHUB_PUBLISH_TOKEN` avec la permission `Issues: Read and write`.
- Sans `blocked` (ou avec `label` omis et `comment: false`), aucun appel HTTP supplémentaire n’est émis.
- Un `label` vide/blanc, contenant un caractère de contrôle ou égal à un label de `tracker.required_labels` (insensible à la casse) rend la configuration invalide.
- Le label de routage est conservé sur l’issue ; tant que `blocked.label` figure sur l’issue, Meloetta la considère inéligible (aucune boucle en cours d’exécution ni après redémarrage).

## 2. Contrat HTTP GitHub (`Publisher::report_blocked`)

Toutes les requêtes utilisent le jeton `MELOETTA_GITHUB_PUBLISH_TOKEN` (`Authorization: Bearer <token>`), `Accept: application/vnd.github+json`, `User-Agent: meloetta`, et partagent la gestion de limite de débit de `Publisher`.

1. **Vérification de l’issue** :
   - `GET /repos/{owner}/{repo}/issues/{number}`
   - Vérifie `number == issue`, `id == ticket.id`, `pull_request` nul.
   - Si `state != "open"`, aucune écriture n’est effectuée et l’opération retourne `Ok(())`.
2. **Pose du label** (uniquement si `blocked.label` est défini) :
   - Compare `blocked.label` aux labels retournés (insensible à la casse).
   - Si absent : `POST /repos/{owner}/{repo}/issues/{number}/labels` avec `{"labels": ["<label>"]}` et vérification de la présence du label dans la réponse.
   - Si déjà présent : aucun appel `POST`.
3. **Commentaire dédupliqué** (uniquement si `blocked.comment` vaut `true`) :
   - Marqueur déterministe : `<!-- meloetta:blocked reason=<code_motif> -->` (caractères de contrôle et `-->` neutralisés).
   - Lecture paginée : `GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100&page=<p>` jusqu’à trouver le marqueur ou une page de moins de 100 éléments (plafond de sécurité : 50 pages).
   - Si le marqueur existe déjà dans un commentaire : aucun appel `POST`.
   - Sinon : `POST /repos/{owner}/{repo}/issues/{number}/comments` avec `{"body": "<corps>"}`.

## 3. Format du commentaire synthétique

```markdown
<!-- meloetta:blocked reason=antigravity_permission_denied -->
Meloetta a interrompu le traitement automatique de ce ticket (échec définitif).

- **Agent** : Antigravity (`antigravity`)
- **Motif** : Action refusée par Antigravity (`antigravity_permission_denied`)

Extrait :
> <extrait sanitisé et borné à 500 caractères max, sans secrets ni `<!--`>
```

- Lorsque `agent_kind` est absent (blocage purement orchestrateur), la ligne indique `- **Agent** : Meloetta (orchestrateur)`.
- Le bloc `Extrait :` est omis si aucun extrait non vide n’est disponible après sanitisation.

## 4. Observabilité et tolérance aux pannes

- En cas de succès : log structuré `info` avec `event = "blocked_reported"`, `issue_id`, `issue_identifier`, `agent_kind`, `reason`.
- En cas d’erreur API, réseau, HTTP non-2xx, limite de débit ou réponse invalide : log structuré `warn` avec `event = "blocked_report_failed"`, `issue_id`, `issue_identifier`, `agent_kind`, `reason`, `error`. L’orchestrateur ne s’interrompt pas et maintient le ticket dans son ensemble bloqué.
