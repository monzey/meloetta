# Contrat — Reprise sur conflit

- `github_handoff` signale un calcul en cours ou un conflit confirmé dans son diagnostic avant toute interrogation de la CI. Le suivi autonome reprend la cible vérifiée.
- Un calcul en cours garde le motif `ci_waiting`. Pour un conflit, `pr_merge_conflict` signale la détection et le motif de relance. La CI reste une observation indépendante.
- L’import utilise `refs/remotes/meloetta/<base>` dans la copie du ticket. Le dépôt temporaire reçoit l’accès GitHub. Le transfert final ne reçoit aucun jeton et préserve le HEAD, l’index, le réglage de `origin` et le dépôt source. Un échec garde le ticket en suivi et déclenche une nouvelle observation après backoff.
- Après import, l’agent reçoit les consignes de fusion de cette référence, de résolution des divergences sans rebase, de vérification du workflow et de remise de la même PR via `github_publish` puis `github_handoff`.
