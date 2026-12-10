# Contrat — Suivi de CI et reprise

Dans les routes du [tableau de bord](../../011-live-dashboard/contracts/dashboard.md), `review.ci` reste nullable. Quand Meloetta observe la CI, l’objet contient `status`, `observed_at` et `run_url` (lien public ou `null`). Un run encore absent peut être observé avec l’état `pending` et un lien nul. Un échec de lecture conserve l’observation existante.

La file `retrying` indique le prochain contrôle avec un motif de suivi et un agent nul. La veille ne compte pas dans `running`. Après échec définitif, la relance annonce le motif d’échec de CI et le prompt de reprise contient le SHA et le lien du run. Les outils de publication et de remise conservent leurs entrées et leur réponse de succès.
