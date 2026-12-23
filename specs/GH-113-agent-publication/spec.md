# Publication pilotée par le workflow

Symphony §§2.2, 3.2, 9.3, 10.5 et 11.5 confient la politique au dépôt et les accès de service à l’hôte.

## Scénarios et tests
- US1 P1 — L’équipe choisit via son workflow ou sa marketplace la source, la cible et le contenu. Une copie partie de main peut livrer une feature vers develop ou un hotfix vers main.
- US2 P1 — L’agent déclare une PR ouverte avec ses propres accès. Une mauvaise tête, un autre dépôt ou un mauvais ticket entraîne un refus.
- US3 P1 — Après redémarrage ou changement d’agent, retrouver la même PR pour la CI, les commentaires et les conflits, même avec tracker séparé.

## Exigences
- FR-001 Limiter les écritures de l’hôte aux branches autorisées et au commit courant.
- FR-002 Vérifier la déclaration auprès de GitHub sans transférer les accès.
- FR-003 Conserver dépôt, numéro, branches et SHA par ticket, reprendre les anciennes publications et respecter la politique de remise.
- FR-004 Séparer le départ de copie des cibles et fournir les références du workflow.

## Hypothèses et limites
Branches dans le dépôt de publication, stockage hôte conservé entre tentatives. Refuser toute association ambiguë ou fermée.

## Critères de succès
- SC-001 Trois parcours passent sans modification du service (GitHub Flow, feature et hotfix).
- SC-002 Une déclaration puis une reprise donnent une seule PR, zéro écriture hors périmètre.
