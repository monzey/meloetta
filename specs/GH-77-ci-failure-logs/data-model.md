# Données GH-77

- **Run CI** — Statut `pending`, `success`, `failed`, `unknown` ou `unavailable`. Lien GitHub du run ou valeur nulle si aucun run n’a été identifié. Diagnostic des jobs uniquement pour le statut `failed`.
- **Job en échec** — Nom et étape nettoyés, chacun limité à 256 octets UTF-8. Étape nulle si indisponible. Conclusion `failure`, `timed_out` ou `cancelled`. Lien GitHub construit à partir du dépôt et des identifiants numériques du run et du job. Au plus trois jobs.
- **Log** — Statut `available` avec extrait de 40 lignes et 4 Kio UTF-8 maximum, accompagné de `truncated`, ou statut `unavailable` sans extrait. La somme des extraits est limitée à 12 Kio.
