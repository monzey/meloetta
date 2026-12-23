# GH-114 — Revue automatique facultative

## Scénarios et tests
- US1 P1 — Un responsable configure un relecteur indépendant. Après publication et succès CI, il examine le ticket et la PR. Son accord permet la remise configurée.
- US2 P1 — Sur demande motivée, le développeur reprend sa copie et publie sur la même PR. Le nouveau commit passe à nouveau les contrôles et la revue.
- US3 P2 — Après interruption, l’opérateur retrouve la décision ou la tentative en attente. PR fermée, validation périmée, échec définitif ou limite atteinte empêchent la remise.

## Exigences
- FR1 — Conserver le parcours humain par défaut et laisser stratégie, agent, instructions et destination au workflow (Symphony §3.2, §11.5).
- FR2 — Lier le verdict explicite à la PR ouverte et au commit contrôlé. Revérifier avant remise.
- FR3 — Transmettre les observations à la reprise et exiger un nouveau commit pour les corrections.
- FR4 — Conserver étape, cible, compteur et observations entre tentatives. Respecter quotas, concurrence, réconciliation et borne configurée (§7–8).

## Entités et hypothèses
Chaque cycle appartient à un ticket. La copie persiste et le projet dispose déjà du suivi de PR et de CI. Une tentative interrompue sans verdict peut être rejouée.

## Critères de succès
SC1 — Une remise sans intervention après accord et zéro remise sans accord valide en mode automatique.
SC2 — Deux commits successifs sur une PR donnent deux revues en cas de correction, sans répéter une décision enregistrée après redémarrage.
SC3 — Aucun dépassement de la limite et aucun changement requis des workflows existants.
